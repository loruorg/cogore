pub mod discord;
pub mod marks;
pub mod notice_history;
pub mod outreach;
pub mod telegram;

use sqlx::{PgPool, postgres::PgPoolOptions};

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(20)
        .min_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(url)
        .await
}

/// Applies pending migrations. It needs the migration owner role.
///
/// Rollback safety (docs/runbooks/rollback.md): migrations are expand-then-contract,
/// so an older release can run on a newer schema. A newer applied version that this
/// program does not know is ignored, not an error. A changed checksum still fails.
/// When nothing is pending, this function only reads the history table, so a runtime
/// role without schema rights passes it.
pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    if schema_status(pool).await? == SchemaStatus::Current {
        return Ok(());
    }
    let migrator = sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Borrowed(&*MIGRATOR.migrations),
        ignore_missing: true,
        locking: MIGRATOR.locking,
        no_tx: MIGRATOR.no_tx,
        table_name: MIGRATOR.table_name.clone(),
        create_schemas: MIGRATOR.create_schemas.clone(),
    };
    migrator.run(pool).await
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaStatus {
    /// Every migration that this program knows is applied with the same checksum.
    Current,
    /// These known versions are not applied yet. Run `cogore-api migrate` first.
    Pending(Vec<i64>),
}

/// Reads the migration history. It never changes the schema.
pub async fn schema_status(pool: &PgPool) -> Result<SchemaStatus, sqlx::migrate::MigrateError> {
    // MIGRATOR uses the default history table; a unit test keeps this name true.
    let exists: bool = sqlx::query_scalar("SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
        .fetch_one(pool)
        .await?;
    let known = MIGRATOR
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration());
    if !exists {
        return Ok(SchemaStatus::Pending(
            known.map(|migration| migration.version).collect(),
        ));
    }
    let applied: Vec<(i64, Vec<u8>, bool)> =
        sqlx::query_as("SELECT version, checksum, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(pool)
            .await?;
    if let Some((version, _, _)) = applied.iter().find(|(_, _, success)| !success) {
        return Err(sqlx::migrate::MigrateError::Dirty(*version));
    }
    let applied: std::collections::BTreeMap<i64, Vec<u8>> = applied
        .into_iter()
        .map(|(version, checksum, _)| (version, checksum))
        .collect();
    let mut pending = Vec::new();
    for migration in known {
        match applied.get(&migration.version) {
            Some(checksum) if checksum.as_slice() == migration.checksum.as_ref() => {}
            Some(_) => {
                return Err(sqlx::migrate::MigrateError::VersionMismatch(
                    migration.version,
                ));
            }
            None => pending.push(migration.version),
        }
    }
    Ok(if pending.is_empty() {
        SchemaStatus::Current
    } else {
        SchemaStatus::Pending(pending)
    })
}

/// For programs that must not migrate (the worker): fail when the schema is behind.
pub async fn ensure_schema(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    match schema_status(pool).await? {
        SchemaStatus::Current => Ok(()),
        SchemaStatus::Pending(versions) => Err(sqlx::migrate::MigrateError::Execute(
            sqlx::Error::Protocol(format!(
                "The database schema is behind this release. Run `cogore-api migrate` first. Pending: {versions:?}"
            )),
        )),
    }
}

pub async fn ready(pool: &PgPool) -> bool {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(pool)
        .await
        .is_ok_and(|value| value == 1)
}

/// Complete a queued deletion only if the same request is still active and due.
/// Object deletion uses durable jobs. Verified runs keep their anonymous scores.
pub async fn delete_account_if_due(
    pool: &PgPool,
    user: uuid::Uuid,
    requested_at: i64,
    now: time::OffsetDateTime,
) -> Result<bool, sqlx::Error> {
    use sqlx::Row;
    let mut tx = pool.begin().await?;
    let deleted_at: Option<Option<time::OffsetDateTime>> =
        sqlx::query_scalar("SELECT deleted_at FROM users WHERE id=$1 FOR UPDATE")
            .bind(user)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(Some(deleted_at)) = deleted_at else {
        return Ok(false);
    };
    if deleted_at.unix_timestamp() != requested_at || deleted_at + time::Duration::days(7) > now {
        return Ok(false);
    }
    if marks::defer_daily_delete(&mut tx, user, requested_at, now).await? {
        tx.commit().await?;
        return Ok(false);
    }
    // A share image key comes from a hash of the card input. A level preview
    // or a card that another share also uses is not this person's object.
    let keys=sqlx::query("SELECT r2_key AS key, 'private' AS bucket FROM boards WHERE owner_id=$1 AND r2_key IS NOT NULL UNION SELECT s.og_key AS key, 'public' AS bucket FROM shares s WHERE s.owner_id=$1 AND s.og_key IS NOT NULL AND s.og_key NOT LIKE 'og/level/%' AND NOT EXISTS(SELECT 1 FROM shares o WHERE o.og_key=s.og_key AND o.owner_id IS DISTINCT FROM $1) UNION SELECT object_key AS key, 'private' AS bucket FROM account_exports WHERE user_id=$1")
        .bind(user).fetch_all(&mut *tx).await?;
    for row in keys {
        let key: String = row.get("key");
        let bucket: String = row.get("bucket");
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'storage.delete',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING")
            .bind(uuid::Uuid::now_v7()).bind(serde_json::json!({"key":key,"bucket":bucket})).bind(now).bind(format!("storage.delete:{key}")).execute(&mut *tx).await?;
    }
    let documents: Vec<String> = sqlx::query_scalar("SELECT id FROM boards WHERE owner_id=$1")
        .bind(user)
        .fetch_all(&mut *tx)
        .await?;
    for doc in documents {
        sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'sync.delete',$2,$3,$4) ON CONFLICT(dedupe_key) DO NOTHING").bind(uuid::Uuid::now_v7()).bind(serde_json::json!({"docId":doc})).bind(now).bind(format!("sync-delete:{doc}")).execute(&mut *tx).await?;
    }
    // Share title reviews hold text that this person wrote.
    sqlx::query("DELETE FROM moderation_flags WHERE subject_kind IN ('share','share_text') AND subject_id IN (SELECT id FROM shares WHERE owner_id=$1)")
        .bind(user).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM shares WHERE owner_id=$1")
        .bind(user)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM email_codes WHERE email_hash IN (SELECT email_hash FROM email_codes WHERE user_id=$1)").bind(user).execute(&mut *tx).await?;
    // Remove private review snapshots before their source rows lose the owner key.
    sqlx::query("DELETE FROM moderation_flags WHERE reporter_id=$1 OR (subject_kind IN ('profile','profile_text') AND subject_id=$1::text) OR (subject_kind IN ('room','room_text') AND subject_id IN (SELECT id FROM rooms WHERE owner_id=$1)) OR (subject_kind='chat_message' AND subject_id IN (SELECT id::text FROM room_messages WHERE user_id=$1 OR room_id IN (SELECT id FROM rooms WHERE owner_id=$1))) OR (subject_kind='user_level' AND subject_id IN (SELECT id FROM user_levels WHERE owner_id=$1))").bind(user).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM feedback WHERE user_id=$1")
        .bind(user)
        .execute(&mut *tx)
        .await?;
    notice_history::before_account_delete(&mut tx, user).await?;
    erase_job_records(&mut tx, user, now).await?;
    sqlx::query("DELETE FROM users WHERE id=$1")
        .bind(user)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

/// Job rows keep no trace of a deleted account. A pending job for the account
/// has nothing left to do. Object and document deletion jobs keep their keys,
/// because they still have work to do; their keys hold no account id.
/// The worker job `privacy.erase_cache` then removes the account from Redis
/// and clears its own payload. It runs 5 minutes later, after every request
/// that read the account before the deletion has ended (the longest request
/// limit is 60 s), so a late cache write is removed too.
async fn erase_job_records(
    tx: &mut sqlx::PgConnection,
    user: uuid::Uuid,
    now: time::OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let marker = format!("%{user}%");
    sqlx::query("UPDATE jobs SET status=CASE WHEN status='pending' THEN 'done' ELSE status END,payload='{\"erased\":true}'::jsonb,dedupe_key='erased:'||id::text,last_error=NULL WHERE kind NOT IN ('storage.delete','storage.delete_unclaimed','sync.delete') AND (payload::text LIKE $1 OR dedupe_key LIKE $1)")
        .bind(&marker).execute(&mut *tx).await?;
    let job = uuid::Uuid::now_v7();
    sqlx::query("INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'privacy.erase_cache',$2,$3,$4)")
        .bind(job).bind(serde_json::json!({"userId":user})).bind(now + time::Duration::minutes(5))
        .bind(format!("privacy.erase_cache:{job}")).execute(tx).await?;
    Ok(())
}

/// Free text with known identity data stays in the private local review queue.
pub async fn text_has_identity(pool: &PgPool, text: &str) -> Result<bool, sqlx::Error> {
    let private_marker = text.contains('@')
        || text.split_whitespace().any(|word| {
            let word = word.trim_matches(['(', ')', '[', ']', ',', ';']);
            word.chars().filter(|c| c.is_ascii_digit()).count() >= 7
                || word.parse::<std::net::IpAddr>().is_ok()
                || uuid::Uuid::parse_str(word).is_ok()
        });
    if private_marker {
        return Ok(true);
    }
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE position(lower(handle) IN lower($1))>0 OR (char_length(display_name)>=3 AND position(lower(display_name) IN lower($1))>0) OR (email IS NOT NULL AND position(lower(email::text) IN lower($1))>0))").bind(text).fetch_one(pool).await
}

/// A durable invalidation for a message change. Its consumer reloads current SQL
/// state, so a delayed notification cannot restore an older message status.
pub async fn enqueue_room_notification(
    connection: &mut sqlx::PgConnection,
    message: uuid::Uuid,
    now: time::OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let doc: Option<String> = sqlx::query_scalar(
        "SELECT r.board_id FROM room_messages m JOIN rooms r ON r.id=m.room_id WHERE m.id=$1",
    )
    .bind(message)
    .fetch_optional(&mut *connection)
    .await?;
    if let Some(doc) = doc {
        let id = uuid::Uuid::now_v7();
        sqlx::query(
            "INSERT INTO jobs(id,kind,payload,run_at,dedupe_key) VALUES($1,'room.notify',$2,$3,$4)",
        )
        .bind(id)
        .bind(serde_json::json!({"docId":doc,"messageId":message}))
        .bind(now)
        .bind(format!("room.notify:{id}"))
        .execute(connection)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_history_table_name_matches_the_status_queries() {
        assert_eq!(super::MIGRATOR.table_name, "_sqlx_migrations");
        assert!(super::MIGRATOR.locking);
    }
}
