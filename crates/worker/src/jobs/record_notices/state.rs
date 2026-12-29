use super::*;

#[derive(Clone)]
pub(super) struct Pin {
    pub user: Uuid,
    pub incarnation: i64,
    pub record: Option<i64>,
    pub digest: Option<i64>,
    pub date: Date,
    pub cursor: Option<Uuid>,
    pub best: Best,
}
pub(super) struct Source {
    pub run: Uuid,
    pub user: Uuid,
    pub revision: i64,
    pub before: i64,
    pub epoch: i64,
    pub eligible: bool,
    pub level: String,
    pub seed: String,
    pub sim: String,
    pub content: String,
    pub accepted: OffsetDateTime,
    pub new: Metrics,
    pub phase: String,
    pub cursor: Option<Uuid>,
    pub previous: Best,
    pub friend_cursor: Option<Uuid>,
    pub recipient: Option<Pin>,
}
const SELECT: &str = "SELECT s.*,new_cost::float8 AS new_cost_value,new_p99::float8 AS new_p99_value,new_parts::bigint AS new_parts_value,(source_best).cost::float8 AS old_cost,(source_best).p99::float8 AS old_p99,(source_best).parts::bigint AS old_parts,(source_best).cost_run AS old_cost_run,(source_best).p99_run AS old_p99_run,(source_best).parts_run AS old_parts_run,(recipient_best).cost::float8 AS target_cost,(recipient_best).p99::float8 AS target_p99,(recipient_best).parts::bigint AS target_parts,(recipient_best).cost_run AS target_cost_run,(recipient_best).p99_run AS target_p99_run,(recipient_best).parts_run AS target_parts_run FROM notice_record_sources s WHERE source_run_id=$1";
impl Source {
    pub async fn load(
        connection: &mut PgConnection,
        run: Uuid,
        lock: bool,
    ) -> Result<Option<Self>, JobError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "{SELECT}{}",
            if lock { " FOR UPDATE" } else { "" }
        )))
        .bind(run)
        .fetch_optional(connection)
        .await?;
        row.map(|row| {
            let recipient = row
                .try_get::<Option<Uuid>, _>("recipient_id")?
                .map(|user| {
                    Ok::<_, JobError>(Pin {
                        user,
                        incarnation: row.try_get("recipient_incarnation")?,
                        record: row.try_get("recipient_record_generation")?,
                        digest: row.try_get("recipient_digest_generation")?,
                        date: row.try_get("recipient_bucket")?,
                        cursor: row.try_get("recipient_cursor")?,
                        best: best(&row, "target")?,
                    })
                })
                .transpose()?;
            Ok(Self {
                run,
                user: row.try_get("user_id")?,
                revision: row.try_get("acceptance_revision")?,
                before: row.try_get("before_revision")?,
                epoch: row.try_get("visibility_epoch")?,
                eligible: row.try_get("source_eligible")?,
                level: row.try_get("level_ref")?,
                seed: row.try_get("seed")?,
                sim: row.try_get("sim_version")?,
                content: row.try_get("content_version")?,
                accepted: row.try_get("accepted_at")?,
                new: Metrics([
                    row.try_get("new_cost_value")?,
                    row.try_get("new_p99_value")?,
                    row.try_get::<Option<i64>, _>("new_parts_value")?
                        .map(|n| n as f64),
                ]),
                phase: row.try_get("phase")?,
                cursor: row.try_get("source_cursor")?,
                previous: best(&row, "old")?,
                friend_cursor: row.try_get("friend_cursor")?,
                recipient,
            })
        })
        .transpose()
    }
    pub fn same_cursor(&self, other: &Self) -> bool {
        self.phase == other.phase
            && self.cursor == other.cursor
            && self.friend_cursor == other.friend_cursor
            && self.recipient.as_ref().map(|p| (p.user, p.cursor))
                == other.recipient.as_ref().map(|p| (p.user, p.cursor))
    }
    pub fn target(&self) -> Target<'_> {
        Target {
            level: &self.level,
            seed: &self.seed,
            sim: &self.sim,
            content: &self.content,
        }
    }
    pub fn valid_time(&self, now: OffsetDateTime) -> bool {
        self.accepted <= now && now - self.accepted <= Duration::days(7)
    }
    pub async fn current_peer(
        &self,
        connection: &mut PgConnection,
        now: OffsetDateTime,
    ) -> Result<bool, JobError> {
        Ok(sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users u JOIN retention_notice_state s ON s.user_id=u.id WHERE u.id=$1 AND u.public_profile AND u.show_on_leaderboards AND u.deleted_at IS NULL AND (u.banned_until IS NULL OR u.banned_until<=$2) AND s.peer_visibility_epoch=$3)")
            .bind(self.user).bind(now).bind(self.epoch).fetch_one(connection).await?)
    }
    pub async fn skip(&mut self, connection: &mut PgConnection) -> Result<(), JobError> {
        self.phase = "skipped".into();
        sqlx::query("UPDATE notice_record_sources SET phase='skipped',recipient_id=NULL,recipient_incarnation=NULL,recipient_record_generation=NULL,recipient_digest_generation=NULL,recipient_bucket=NULL,recipient_cursor=NULL,recipient_best=NULL WHERE source_run_id=$1")
            .bind(self.run).execute(connection).await?;
        self.recipient = None;
        Ok(())
    }
    pub async fn finish(&mut self, connection: &mut PgConnection) -> Result<(), JobError> {
        self.phase = "done".into();
        sqlx::query("UPDATE notice_record_sources SET phase='done' WHERE source_run_id=$1")
            .bind(self.run)
            .execute(connection)
            .await?;
        Ok(())
    }
    pub async fn save_source_page(
        &mut self,
        connection: &mut PgConnection,
        page: notice_history::Page,
    ) -> Result<(), JobError> {
        let mask = if page.done {
            Some((0..3).fold(0i16, |mask, index| {
                if let (Some(old), Some(new)) = (page.best.0[index], self.new.0[index])
                    && new < old.value
                {
                    mask | (1 << index)
                } else {
                    mask
                }
            }))
        } else {
            None
        };
        self.phase = match mask {
            None => "source",
            Some(0) => "skipped",
            Some(_) => "friends",
        }
        .into();
        sqlx::query("UPDATE notice_record_sources SET source_cursor=$2,source_best=ROW(($3::float8[])[1],($3::float8[])[2],($3::float8[])[3]::bigint,($4::uuid[])[1],($4::uuid[])[2],($4::uuid[])[3])::notice_best_projection,improvement_mask=$5,phase=$6 WHERE source_run_id=$1")
            .bind(self.run).bind(page.after).bind(page.best.values().as_slice()).bind(page.best.runs().as_slice()).bind(mask).bind(&self.phase)
            .execute(connection).await?;
        self.cursor = page.after;
        self.previous = page.best;
        Ok(())
    }
    pub async fn set_recipient(
        &mut self,
        connection: &mut PgConnection,
        pin: Pin,
    ) -> Result<(), JobError> {
        sqlx::query("UPDATE notice_record_sources SET recipient_id=$2,recipient_incarnation=$3,recipient_record_generation=$4,recipient_digest_generation=$5,recipient_bucket=$6,recipient_cursor=NULL,recipient_best=ROW(NULL,NULL,NULL,NULL,NULL,NULL)::notice_best_projection WHERE source_run_id=$1")
            .bind(self.run).bind(pin.user).bind(pin.incarnation).bind(pin.record).bind(pin.digest).bind(pin.date)
            .execute(connection).await?;
        self.recipient = Some(pin);
        Ok(())
    }
    pub async fn save_recipient_page(
        &mut self,
        connection: &mut PgConnection,
        page: notice_history::Page,
    ) -> Result<(), JobError> {
        sqlx::query("UPDATE notice_record_sources SET recipient_cursor=$2,recipient_best=ROW(($3::float8[])[1],($3::float8[])[2],($3::float8[])[3]::bigint,($4::uuid[])[1],($4::uuid[])[2],($4::uuid[])[3])::notice_best_projection WHERE source_run_id=$1")
            .bind(self.run).bind(page.after).bind(page.best.values().as_slice()).bind(page.best.runs().as_slice())
            .execute(connection).await?;
        let pin = self.recipient.as_mut().ok_or(JobError::Invalid)?;
        pin.cursor = page.after;
        pin.best = page.best;
        Ok(())
    }
    pub async fn advance_friend(
        &mut self,
        connection: &mut PgConnection,
        user: Uuid,
    ) -> Result<(), JobError> {
        sqlx::query("UPDATE notice_record_sources SET friend_cursor=$2,recipient_id=NULL,recipient_incarnation=NULL,recipient_record_generation=NULL,recipient_digest_generation=NULL,recipient_bucket=NULL,recipient_cursor=NULL,recipient_best=NULL WHERE source_run_id=$1")
            .bind(self.run).bind(user).execute(connection).await?;
        self.friend_cursor = Some(user);
        self.recipient = None;
        Ok(())
    }
}
fn best(row: &PgRow, prefix: &str) -> Result<Best, JobError> {
    let values = [
        row.try_get(format!("{prefix}_cost").as_str())?,
        row.try_get(format!("{prefix}_p99").as_str())?,
        row.try_get::<Option<i64>, _>(format!("{prefix}_parts").as_str())?
            .map(|n| n as f64),
    ];
    let runs = [
        row.try_get(format!("{prefix}_cost_run").as_str())?,
        row.try_get(format!("{prefix}_p99_run").as_str())?,
        row.try_get(format!("{prefix}_parts_run").as_str())?,
    ];
    Ok(Best::checked(values, runs)?)
}
