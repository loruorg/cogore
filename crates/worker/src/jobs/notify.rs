use crate::{Job, JobError, Worker};
use cogore_auth::{
    email::{EmailMessage, UnsubscribeLink},
    notices::{self, Purpose},
};
use serde::Deserialize;
use sqlx::Row;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Payload {
    Scan {
        hour: i64,
        #[serde(default)]
        after: Option<Uuid>,
    },
    Send {
        #[serde(rename = "userId")]
        user: Uuid,
        #[serde(rename = "localDate")]
        local_date: String,
        n: i32,
        #[serde(default, rename = "deliveryStatus")]
        delivery_status: Option<String>,
    },
}
impl Worker {
    pub async fn schedule_daily_reminders(&self) -> Result<(), JobError> {
        let now = self.clock.now();
        let hour = now.unix_timestamp().div_euclid(3600);
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'email.daily_reminder',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
            .bind(Uuid::now_v7()).bind(serde_json::json!({"type":"scan","hour":hour})).bind(now).bind(format!("email.daily_reminder:scan:{hour}")).execute(&self.pool).await?;
        Ok(())
    }
    pub(crate) async fn daily_reminder(&self, job: &Job) -> Result<(), JobError> {
        match serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)? {
            Payload::Scan { hour, after } => self.scan_reminders(job, hour, after).await,
            Payload::Send {
                user,
                local_date,
                n,
                delivery_status,
            } => {
                if delivery_status
                    .as_deref()
                    .is_some_and(|value| !matches!(value, "started" | "complete" | "skipped"))
                {
                    return Err(JobError::Invalid);
                }
                self.send_reminder(job, user, &local_date, n).await
            }
        }
    }
    async fn scan_reminders(
        &self,
        job: &Job,
        hour: i64,
        after: Option<Uuid>,
    ) -> Result<(), JobError> {
        if self.clock.now().unix_timestamp().div_euclid(3600) != hour {
            return Ok(());
        }
        let start =
            OffsetDateTime::from_unix_timestamp(hour.checked_mul(3600).ok_or(JobError::Invalid)?)
                .map_err(|_| JobError::Invalid)?;
        let mut tx = self.pool.begin().await?;
        self.lock_stats_lease(job, &mut tx).await?;
        // Plan this UTC hour, including future half-hour and quarter-hour zone
        // boundaries. A restarted scan can catch up within the same local hour.
        let rows=sqlx::query("WITH eligible AS (SELECT u.id,($1::timestamptz AT TIME ZONE z.name)::date AS local_date,((($1::timestamptz AT TIME ZONE z.name)::date+TIME '09:00') AT TIME ZONE z.name) AS send_at FROM users u JOIN pg_timezone_names z ON z.name=COALESCE(u.prefs->>'timezone','UTC') WHERE u.id>COALESCE($2::uuid,'00000000-0000-0000-0000-000000000000'::uuid) AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$1) AND u.email_verified_at IS NOT NULL AND u.email IS NOT NULL AND u.prefs->'dailyReminder'='true'::jsonb) SELECT e.*,l.n FROM eligible e JOIN daily_levels l ON l.date=(e.send_at AT TIME ZONE 'UTC')::date AND l.status='published' WHERE e.send_at>=$1 AND e.send_at<$3 AND NOT EXISTS(SELECT 1 FROM daily_results d JOIN runs r ON r.id=d.run_id WHERE d.n=l.n AND d.user_id=e.id AND r.verified AND r.report->>'pass'='true') ORDER BY e.id LIMIT 65")
            .bind(start).bind(after).bind(start+Duration::hours(1)).fetch_all(&mut *tx).await?;
        for row in rows.iter().take(64) {
            let user: Uuid = row.get("id");
            let date: Date = row.get("local_date");
            let n: i32 = row.get("n");
            let at: OffsetDateTime = row.get("send_at");
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'email.daily_reminder',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                .bind(Uuid::now_v7()).bind(serde_json::json!({"type":"send","userId":user,"localDate":date.to_string(),"n":n})).bind(at.max(self.clock.now())).bind(send_key(user,&date.to_string())).execute(&mut *tx).await?;
        }
        if rows.len() > 64 {
            let after: Uuid = rows[63].get("id");
            sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'email.daily_reminder',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
                .bind(Uuid::now_v7()).bind(serde_json::json!({"type":"scan","hour":hour,"after":after})).bind(self.clock.now()).bind(format!("email.daily_reminder:continue:{}",job.id)).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
    async fn send_reminder(
        &self,
        job: &Job,
        user: Uuid,
        local_date: &str,
        n: i32,
    ) -> Result<(), JobError> {
        if n <= 0 || local_date.len() != 10 {
            return Err(JobError::Invalid);
        }
        let date = Date::parse(
            local_date,
            &time::format_description::parse_borrowed::<2>("[year]-[month]-[day]")
                .map_err(|_| JobError::Invalid)?,
        )
        .map_err(|_| JobError::Invalid)?;
        match self
            .reminder_status(job, user, local_date)
            .await?
            .as_deref()
        {
            Some("complete" | "skipped") => return Ok(()),
            Some("started") => return Err(JobError::DeliveryUncertain),
            Some(_) => return Err(JobError::Invalid),
            None => {}
        }
        // Persist pause state before the long SMTP account guard. Issuance uses
        // another connection, so the guard must own no uncommitted state write.
        if self
            .refresh_reminder_idle(job, user)
            .await?
            .is_none_or(|value| value.idle)
        {
            self.mark_reminder(job, user, local_date, "skipped").await?;
            return Ok(());
        }
        // Account first; short job transactions second. Renewal only needs the
        // job row. No SMTP wait can hold up its lease update.
        let mut account = self.pool.begin().await?;
        // Take a separate lock first. If it waits for an account edit, the
        // eligibility query below must use the clock after that wait.
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
            .bind(user)
            .fetch_optional(&mut *account)
            .await?;
        let row=sqlx::query("SELECT u.email::text,u.locale FROM users u JOIN pg_timezone_names z ON z.name=COALESCE(u.prefs->>'timezone','UTC') WHERE u.id=$1 AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$2) AND u.email_verified_at IS NOT NULL AND u.email IS NOT NULL AND u.prefs->'dailyReminder'='true'::jsonb AND ($2::timestamptz AT TIME ZONE z.name)::date=$3::date AND EXTRACT(HOUR FROM $2::timestamptz AT TIME ZONE z.name)=9 AND EXISTS(SELECT 1 FROM daily_levels l WHERE l.n=$4 AND l.status='published' AND l.date=($2::timestamptz AT TIME ZONE 'UTC')::date) AND NOT EXISTS(SELECT 1 FROM daily_results d JOIN runs r ON r.id=d.run_id WHERE d.n=$4 AND d.user_id=u.id AND r.verified AND r.report->>'pass'='true') FOR SHARE OF u")
            .bind(user).bind(self.clock.now()).bind(date).bind(n).fetch_optional(&mut *account).await?;
        let Some(row) = row else {
            self.mark_reminder(job, user, local_date, "skipped").await?;
            account.commit().await?;
            return Ok(());
        };
        let Some(activity) = cogore_auth::notice_delivery::activity(&mut account, user).await?
        else {
            return Ok(());
        };
        if cogore_auth::notice_delivery::is_idle(activity.at, self.clock.now())? {
            account.rollback().await?;
            self.refresh_reminder_idle(job, user).await?;
            self.mark_reminder(job, user, local_date, "skipped").await?;
            return Ok(());
        }
        let sender = cogore_auth::email::sender(&self.config)?;
        let keys = self
            .config
            .unsubscribe_keys
            .as_ref()
            .ok_or(cogore_auth::AuthError::NotConfigured)?;
        // Tokens and the persisted send start share one short transaction. The
        // account lock remains held during SMTP, but the lease row does not.
        let mut issuance = self.pool.begin().await?;
        let Some(token) = notices::issue(
            &mut issuance,
            keys,
            user,
            Purpose::DailyReminder,
            self.clock.now(),
        )
        .await?
        else {
            return Err(JobError::NoticeDeferred);
        };
        self.lock_stats_lease(job, &mut issuance).await?;
        let eligible: bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users u JOIN pg_timezone_names z ON z.name=COALESCE(u.prefs->>'timezone','UTC') WHERE u.id=$1 AND ($2::timestamptz AT TIME ZONE z.name)::date=$3::date AND EXTRACT(HOUR FROM $2::timestamptz AT TIME ZONE z.name)=9)")
            .bind(user).bind(self.clock.now()).bind(date).fetch_one(&mut *issuance).await?;
        if !eligible {
            return Ok(());
        }
        if cogore_auth::notice_delivery::is_idle(activity.at, self.clock.now())? {
            issuance.rollback().await?;
            account.rollback().await?;
            self.refresh_reminder_idle(job, user).await?;
            self.mark_reminder(job, user, local_date, "skipped").await?;
            return Ok(());
        }
        let link = UnsubscribeLink::new(&self.config, &token)?;
        let message = reminder_message(
            &row.get::<String, _>("email"),
            &row.get::<String, _>("locale"),
            &self.config.public_site_url,
            n,
            link,
        )?;
        let changed=sqlx::query("UPDATE jobs SET payload=jsonb_set(payload,'{deliveryStatus}','\"started\"'::jsonb) WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3 AND dedupe_key=$4 AND NOT (payload ? 'deliveryStatus')")
            .bind(job.id).bind(job.lease).bind(self.clock.now()).bind(send_key(user,local_date)).execute(&mut *issuance).await?;
        if changed.rows_affected() != 1 {
            return Err(JobError::LeaseLost);
        }
        issuance.commit().await?;
        #[cfg(feature = "integration-tests")]
        if let Some((reached, release)) = &self.reminder_send_gate {
            reached.notify_one();
            release
                .acquire()
                .await
                .map_err(|_| JobError::DeliveryUncertain)?
                .forget();
        }
        // The persisted start can precede a wait. Both time predicates must
        // still hold at the actual attempt boundary. A token cannot force mail.
        let in_slot: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users u JOIN pg_timezone_names z ON z.name=COALESCE(u.prefs->>'timezone','UTC') WHERE u.id=$1 AND ($2::timestamptz AT TIME ZONE z.name)::date=$3::date AND EXTRACT(HOUR FROM $2::timestamptz AT TIME ZONE z.name)=9)")
            .bind(user).bind(self.clock.now()).bind(date).fetch_one(&mut *account).await?;
        let idle = cogore_auth::notice_delivery::is_idle(activity.at, self.clock.now())?;
        if !in_slot || idle {
            account.rollback().await?;
            if idle {
                self.refresh_reminder_idle(job, user).await?;
            }
            self.skip_started_reminder(job, user, local_date).await?;
            return Ok(());
        }
        match tokio::time::timeout(std::time::Duration::from_secs(10), sender.send(message)).await {
            Ok(Ok(())) => {}
            _ => return Err(JobError::DeliveryUncertain),
        }
        self.mark_reminder(job, user, local_date, "complete")
            .await
            .map_err(|_| JobError::DeliveryUncertain)?;
        account.commit().await?;
        Ok(())
    }
    async fn refresh_reminder_idle(
        &self,
        job: &Job,
        user: Uuid,
    ) -> Result<Option<cogore_auth::notice_delivery::IdleState>, JobError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
            .bind(user)
            .fetch_optional(&mut *tx)
            .await?;
        let value = cogore_auth::notice_delivery::refresh(&mut tx, user, self.clock.now()).await?;
        // Account, notice state, then lease. A lost lease rolls back the state.
        self.lock_stats_lease(job, &mut tx).await?;
        tx.commit().await?;
        Ok(value)
    }
    async fn skip_started_reminder(
        &self,
        job: &Job,
        user: Uuid,
        date: &str,
    ) -> Result<(), JobError> {
        let changed = sqlx::query("UPDATE jobs SET payload=jsonb_set(payload,'{deliveryStatus}','\"skipped\"'::jsonb) WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3 AND dedupe_key=$4 AND payload->>'deliveryStatus'='started'")
            .bind(job.id).bind(job.lease).bind(self.clock.now()).bind(send_key(user,date))
            .execute(&self.pool).await?;
        if changed.rows_affected() != 1 {
            return Err(JobError::LeaseLost);
        }
        Ok(())
    }
    async fn reminder_status(
        &self,
        job: &Job,
        user: Uuid,
        date: &str,
    ) -> Result<Option<String>, JobError> {
        let row=sqlx::query("SELECT payload->>'deliveryStatus' AS status FROM jobs WHERE id=$1 AND lease_id=$2 AND status='running' AND locked_until>$3 AND dedupe_key=$4")
            .bind(job.id).bind(job.lease).bind(self.clock.now()).bind(send_key(user,date)).fetch_optional(&self.pool).await?.ok_or(JobError::LeaseLost)?;
        Ok(row.get("status"))
    }
    async fn mark_reminder(
        &self,
        job: &Job,
        user: Uuid,
        date: &str,
        status: &str,
    ) -> Result<(), JobError> {
        let expected = if status == "complete" {
            Some("started")
        } else {
            None
        };
        let changed=sqlx::query("UPDATE jobs SET payload=jsonb_set(payload,'{deliveryStatus}',to_jsonb($1::text)) WHERE id=$2 AND lease_id=$3 AND status='running' AND locked_until>$4 AND dedupe_key=$5 AND (payload->>'deliveryStatus') IS NOT DISTINCT FROM $6")
            .bind(status).bind(job.id).bind(job.lease).bind(self.clock.now()).bind(send_key(user,date)).bind(expected).execute(&self.pool).await?;
        if changed.rows_affected() != 1 {
            return Err(JobError::LeaseLost);
        }
        Ok(())
    }
    #[cfg(feature = "integration-tests")]
    pub fn with_reminder_gate_for_test(
        mut self,
        reached: std::sync::Arc<tokio::sync::Notify>,
        release: std::sync::Arc<tokio::sync::Semaphore>,
    ) -> Self {
        self.reminder_send_gate = Some((reached, release));
        self
    }
}
fn send_key(user: Uuid, date: &str) -> String {
    format!("email.daily_reminder:send:{user}:{date}")
}

fn reminder_message(
    to: &str,
    locale: &str,
    site: &str,
    n: i32,
    unsubscribe: UnsubscribeLink,
) -> Result<EmailMessage, JobError> {
    let texts = cogore_common::notice_text::load(locale).ok_or(JobError::Invalid)?;
    let subject = &texts.subject;
    let play = &texts.play;
    let settings = &texts.settings;
    let prefix = if locale == "en" {
        String::new()
    } else {
        format!("/{locale}")
    };
    let play_url = format!("{}{prefix}/daily/{n}", site.trim_end_matches('/'));
    let settings_url = format!("{}{prefix}/settings", site.trim_end_matches('/'));
    let stop = &texts.stop;
    let stop_url = unsubscribe.url();
    Ok(EmailMessage {
        to: to.into(),
        subject: subject.clone(),
        text: format!("{play}\n{play_url}\n\n{settings}\n{settings_url}\n\n{stop}\n{stop_url}\n"),
        html: format!(
            "<!doctype html><html lang=\"{locale}\"><body><p><a href=\"{}\">{}</a></p><p><a href=\"{}\">{}</a></p><p><a href=\"{}\">{}</a></p></body></html>",
            escape(&play_url),
            escape(play),
            escape(&settings_url),
            escape(settings),
            escape(stop_url),
            escape(stop)
        ),
        unsubscribe: Some(unsubscribe),
    })
}
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn link() -> UnsubscribeLink {
        let config = cogore_common::config::Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            ("PUBLIC_API_URL".into(), "https://api.cogore.test".into()),
        ])
        .unwrap();
        let nonce = cogore_auth::crypto::encode(&[1; 32]);
        UnsubscribeLink::new(&config, &format!("v1.k1.{nonce}.{nonce}")).unwrap()
    }
    #[test]
    fn all_localized_reminders_have_safe_fixed_copy_and_plain_html_links() {
        for locale in [
            "en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr",
        ] {
            let letter = reminder_message(
                "local@example.com",
                locale,
                "https://cogore.test",
                17,
                link(),
            )
            .unwrap();
            assert!(!letter.subject.is_empty());
            assert!(!letter.subject.contains(['\r', '\n']));
            assert!(letter.text.contains("/daily/17"));
            assert!(letter.text.contains("/settings"));
            assert!(letter.html.contains(&format!("lang=\"{locale}\"")));
            assert!(!letter.html.contains("<img"));
            assert!(
                letter
                    .text
                    .contains("https://api.cogore.test/v1/unsubscribe/v1.k1.")
            );
            assert!(letter.unsubscribe.is_some());
            let prefix = if locale == "en" {
                String::new()
            } else {
                format!("/{locale}")
            };
            assert!(
                letter
                    .html
                    .contains(&format!("href=\"https://cogore.test{prefix}/daily/17\""))
            );
        }
        assert_eq!(escape("a<&\"'b"), "a&lt;&amp;&quot;&#39;b");
        assert!(
            reminder_message("local@example.com", "xx", "https://cogore.test", 17, link()).is_err()
        );
    }
}
