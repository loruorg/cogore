//! Privacy jobs. `privacy.retention` enforces the fixed periods in
//! `docs/privacy/retention.md`. `privacy.erase_cache` removes a deleted
//! account from Redis. Change a period here and in that file together.
use crate::{Job, JobError, Worker};
use serde::Deserialize;
use uuid::Uuid;

/// Rows per statement. A full page means that more rows can be due, so the
/// job runs again at once.
pub const PAGE: i64 = 1000;

/// One retention rule. `$1` is the job time and `$2` is the page size.
pub struct Rule {
    pub name: &'static str,
    pub sql: &'static str,
}

/// Fixed rules only. The SQL text holds no input.
pub const RULES: &[Rule] = &[
    Rule {
        name: "email codes and sign-in links after expiry",
        sql: "DELETE FROM email_codes WHERE id IN (SELECT id FROM email_codes WHERE expires_at<=$1 LIMIT $2)",
    },
    Rule {
        name: "pending second-factor sign-ins after expiry",
        sql: "DELETE FROM pending_mfa WHERE token_hash IN (SELECT token_hash FROM pending_mfa WHERE expires_at<=$1 LIMIT $2)",
    },
    Rule {
        name: "sign-in flows after expiry",
        sql: "DELETE FROM auth_flows WHERE token_hash IN (SELECT token_hash FROM auth_flows WHERE expires_at<=$1 LIMIT $2)",
    },
    Rule {
        name: "sessions after the idle or absolute limit",
        sql: "DELETE FROM sessions WHERE id IN (SELECT id FROM sessions WHERE expires_at<=$1 OR idle_expires_at<=$1 LIMIT $2)",
    },
    Rule {
        name: "account recovery after expiry",
        sql: "DELETE FROM account_recovery WHERE id IN (SELECT id FROM account_recovery WHERE expires_at<=$1 LIMIT $2)",
    },
    Rule {
        name: "duel tickets after expiry",
        sql: "DELETE FROM duel_tickets WHERE token_hash IN (SELECT token_hash FROM duel_tickets WHERE expires_at<=$1 LIMIT $2)",
    },
    Rule {
        name: "ghost duel offers after expiry",
        sql: "DELETE FROM duel_ghost_offers WHERE id IN (SELECT id FROM duel_ghost_offers WHERE expires_at<=$1 LIMIT $2)",
    },
    Rule {
        name: "room invites after expiry",
        sql: "DELETE FROM room_invites WHERE token_hash IN (SELECT token_hash FROM room_invites WHERE expires_at<=$1 LIMIT $2)",
    },
    Rule {
        name: "push subscriptions after expiry",
        sql: "DELETE FROM push_subscriptions WHERE id IN (SELECT id FROM push_subscriptions WHERE expires_at<=$1 LIMIT $2)",
    },
    Rule {
        name: "unsubscribe links 30 days after expiry",
        sql: "DELETE FROM unsubscribe_tokens WHERE nonce_hash IN (SELECT nonce_hash FROM unsubscribe_tokens WHERE expires_at<=$1-INTERVAL '30 days' LIMIT $2)",
    },
    Rule {
        name: "IP hashes in the security log after 90 days",
        sql: "UPDATE audit_log SET ip_hash=NULL WHERE id IN (SELECT id FROM audit_log WHERE ip_hash IS NOT NULL AND created_at<=$1-INTERVAL '90 days' LIMIT $2)",
    },
    Rule {
        name: "security log after 400 days",
        sql: "DELETE FROM audit_log WHERE id IN (SELECT id FROM audit_log WHERE created_at<=$1-INTERVAL '400 days' LIMIT $2)",
    },
    Rule {
        name: "run upload receipts after 90 days",
        sql: "DELETE FROM run_idempotency WHERE ctid IN (SELECT ctid FROM run_idempotency WHERE created_at<=$1-INTERVAL '90 days' LIMIT $2)",
    },
    Rule {
        name: "feedback after 365 days",
        sql: "DELETE FROM feedback WHERE id IN (SELECT id FROM feedback WHERE created_at<=$1-INTERVAL '365 days' LIMIT $2)",
    },
    Rule {
        name: "resolved reports and reviews 400 days after the decision",
        sql: "DELETE FROM moderation_flags WHERE id IN (SELECT id FROM moderation_flags WHERE resolved_at<=$1-INTERVAL '400 days' LIMIT $2)",
    },
    Rule {
        name: "room chat messages after 365 days",
        sql: "DELETE FROM room_messages WHERE id IN (SELECT id FROM room_messages WHERE created_at<=$1-INTERVAL '365 days' LIMIT $2)",
    },
    Rule {
        name: "code practice sessions, uploads and feedback after 30 days",
        sql: "DELETE FROM code_sessions WHERE id IN (SELECT id FROM code_sessions WHERE created_at<=$1-INTERVAL '30 days' LIMIT $2)",
    },
    // SKIP LOCKED: a sync that brings an item back at this moment keeps it.
    Rule {
        name: "deleted study items after 90 days",
        sql: "DELETE FROM study_items WHERE (user_id,kind,key) IN (SELECT user_id,kind,key FROM study_items WHERE value IS NULL AND changed_at<=$1-INTERVAL '90 days' LIMIT $2 FOR UPDATE SKIP LOCKED)",
    },
    Rule {
        name: "times of study data deletions after 90 days",
        sql: "UPDATE study_state SET wiped_at=NULL WHERE user_id IN (SELECT user_id FROM study_state WHERE wiped_at<=$1-INTERVAL '90 days' LIMIT $2 FOR UPDATE SKIP LOCKED)",
    },
    Rule {
        name: "finished and failed jobs after 30 days",
        sql: "DELETE FROM jobs WHERE id IN (SELECT id FROM jobs WHERE status IN ('done','failed') AND run_at<=$1-INTERVAL '30 days' LIMIT $2)",
    },
];

/// Accounts with in-app notices older than 90 days, per run.
const NOTICE_OWNERS: i64 = 50;

impl Worker {
    /// Queue one retention run per hour. The dedupe key holds no personal data.
    pub async fn schedule_privacy_retention(&self) -> Result<(), JobError> {
        let now = self.clock.now();
        let hour = now
            .replace_minute(0)
            .and_then(|at| at.replace_second(0))
            .and_then(|at| at.replace_nanosecond(0))
            .map_err(|_| JobError::Invalid)?;
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'privacy.retention','{}',$2,$3) ON CONFLICT(dedupe_key) DO NOTHING")
            .bind(Uuid::now_v7())
            .bind(now)
            .bind(format!("privacy.retention:{}", hour.unix_timestamp()))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub(crate) async fn privacy_retention(&self, _job: &Job) -> Result<(), JobError> {
        let now = self.clock.now();
        let mut more = false;
        for rule in RULES {
            let changed = sqlx::query(sqlx::AssertSqlSafe(rule.sql))
                .bind(now)
                .bind(PAGE)
                .execute(&self.pool)
                .await?
                .rows_affected();
            if changed > 0 {
                tracing::info!(rule = rule.name, rows = changed, "Privacy retention");
            }
            more |= changed >= PAGE as u64;
        }
        more |= self.prune_old_notices(now).await?;
        if more {
            Err(JobError::Continue)
        } else {
            Ok(())
        }
    }

    /// In-app notices live at most 90 days. The notice code prunes when it
    /// writes; this removes old notices for accounts with no new notice.
    async fn prune_old_notices(&self, now: time::OffsetDateTime) -> Result<bool, JobError> {
        use cogore_db::notice_history::display;
        let owners: Vec<Uuid> = sqlx::query_scalar("SELECT DISTINCT user_id FROM retention_notices WHERE created_at<$1-INTERVAL '90 days' LIMIT $2")
            .bind(now)
            .bind(NOTICE_OWNERS)
            .fetch_all(&self.pool)
            .await?;
        let mut more = owners.len() as i64 >= NOTICE_OWNERS;
        for owner in owners {
            let mut tx = self.pool.begin().await?;
            sqlx::query("SELECT notice_before_write()")
                .execute(&mut *tx)
                .await?;
            let present: Option<Uuid> =
                sqlx::query_scalar("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
                    .bind(owner)
                    .fetch_optional(&mut *tx)
                    .await?;
            if present.is_none() {
                continue;
            }
            more |= display::prune(&mut tx, owner, now, 100).await? == display::Pruned::More;
            tx.commit().await?;
        }
        Ok(more)
    }

    /// Remove a deleted account from Redis: rate-limit counters, the second
    /// factor lock, the duel queue and leaderboard caches. Then clear the
    /// account id from this job's own payload.
    pub(crate) async fn erase_account_cache(&self, job: &Job) -> Result<(), JobError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Payload {
            user_id: Uuid,
        }
        if job.payload.get("erased").is_some() {
            return Ok(());
        }
        let payload: Payload =
            serde_json::from_value(job.payload.clone()).map_err(|_| JobError::Invalid)?;
        let user = payload.user_id;
        let live: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE id=$1)")
            .bind(user)
            .fetch_one(&self.pool)
            .await?;
        if !live && let Some(client) = &self.redis {
            let mut redis = client.get_multiplexed_async_connection().await?;
            let ns = &self.namespace;
            let member = user.to_string();
            let subject = cogore_auth::crypto::encode(user.as_bytes());
            let mut doomed: Vec<String> = vec![format!("{ns}:mfa:fail:{member}")];
            doomed.extend(scan(&mut redis, &format!("{ns}:rl:*:{subject}"), None).await?);
            let _: i64 = redis::cmd("DEL")
                .arg(&doomed)
                .query_async(&mut redis)
                .await?;
            let mut sets = vec![format!("{ns}:duel:q:live"), format!("{ns}:duel:q:chaos")];
            sets.extend(scan(&mut redis, &format!("{ns}:lb:*"), Some("zset")).await?);
            for set in sets {
                let _: i64 = redis::cmd("ZREM")
                    .arg(&set)
                    .arg(&member)
                    .query_async(&mut redis)
                    .await?;
            }
        }
        let changed = sqlx::query("UPDATE jobs SET payload='{\"erased\":true}'::jsonb WHERE id=$1 AND lease_id=$2 AND status='running'")
            .bind(job.id)
            .bind(job.lease)
            .execute(&self.pool)
            .await?
            .rows_affected();
        if changed == 1 {
            Ok(())
        } else {
            Err(JobError::LeaseLost)
        }
    }
}

async fn scan(
    redis: &mut redis::aio::MultiplexedConnection,
    pattern: &str,
    kind: Option<&str>,
) -> Result<Vec<String>, JobError> {
    let mut cursor = 0_u64;
    let mut keys = Vec::new();
    loop {
        let mut command = redis::cmd("SCAN");
        command
            .arg(cursor)
            .arg("MATCH")
            .arg(pattern)
            .arg("COUNT")
            .arg(500);
        if let Some(kind) = kind {
            command.arg("TYPE").arg(kind);
        }
        let (next, page): (u64, Vec<String>) = command.query_async(redis).await?;
        keys.extend(page);
        cursor = next;
        if cursor == 0 {
            break;
        }
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_bounded_and_fixed() {
        for rule in RULES {
            assert!(
                rule.sql.contains("LIMIT $2"),
                "{} has no page bound",
                rule.name
            );
            assert!(rule.sql.contains("$1"), "{} has no time bound", rule.name);
            assert!(!rule.name.contains('\u{2014}'));
        }
    }
}
