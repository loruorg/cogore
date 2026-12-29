//! Notice consent and private token storage. Callers lock the account before
//! changing consent or issuing a link. A job must commit issuance before SMTP.
use crate::{AuthError, unsubscribe};
use cogore_common::config::NoticeKeys;
use sqlx::{PgConnection, PgPool, Row};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

pub const TOKEN_LIMIT: i64 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    DailyReminder,
    FriendRecordNotices,
    FriendDigest,
}

impl Purpose {
    pub const ALL: [Self; 3] = [
        Self::DailyReminder,
        Self::FriendRecordNotices,
        Self::FriendDigest,
    ];
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "dailyReminder" => Some(Self::DailyReminder),
            "friendRecordNotices" => Some(Self::FriendRecordNotices),
            "friendDigest" => Some(Self::FriendDigest),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::DailyReminder => "dailyReminder",
            Self::FriendRecordNotices => "friendRecordNotices",
            Self::FriendDigest => "friendDigest",
        }
    }
    pub fn preference(self) -> &'static str {
        match self {
            Self::DailyReminder => "dailyReminder",
            Self::FriendRecordNotices => "friendRecordNotices",
            Self::FriendDigest => "friendRecordDigest",
        }
    }
    fn column(self) -> &'static str {
        match self {
            Self::DailyReminder => "daily_reminder_generation",
            Self::FriendRecordNotices => "friend_record_generation",
            Self::FriendDigest => "friend_digest_generation",
        }
    }
}

pub async fn ensure(connection: &mut PgConnection, user: Uuid) -> Result<(), AuthError> {
    sqlx::query("INSERT INTO retention_notice_state(user_id) VALUES($1) ON CONFLICT DO NOTHING")
        .bind(user)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn generation(
    connection: &mut PgConnection,
    user: Uuid,
    purpose: Purpose,
) -> Result<i64, AuthError> {
    // The column is selected only by the closed enum, never from request text.
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT {} FROM retention_notice_state WHERE user_id=$1",
        purpose.column()
    )))
    .bind(user)
    .fetch_one(connection)
    .await?)
}

pub async fn advance(
    connection: &mut PgConnection,
    user: Uuid,
    purpose: Purpose,
) -> Result<i64, AuthError> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("UPDATE retention_notice_state SET {0}={0}+1 WHERE user_id=$1 AND {0}<9223372036854775807 RETURNING {0}",purpose.column())))
        .bind(user).fetch_optional(connection).await?.ok_or(AuthError::Unavailable)
}

/// Check before serving and before issuance. The common lock serializes a key
/// deployment and issuance, so a stale process cannot issue using an old ring.
pub async fn check_registry(
    connection: &mut PgConnection,
    keys: Option<&NoticeKeys>,
    now: OffsetDateTime,
) -> Result<(), AuthError> {
    let rows = sqlx::query("SELECT id,fingerprint,last_token_expires_at FROM unsubscribe_keys WHERE last_token_expires_at>$1")
        .bind(now).fetch_all(&mut *connection).await?;
    for row in rows {
        let id: String = row.get("id");
        let key = keys
            .and_then(|keys| keys.entries.get(&id))
            .ok_or(AuthError::NotConfigured)?;
        let expires: OffsetDateTime = row.get("last_token_expires_at");
        if unsubscribe::fingerprint(key.key.expose())? != row.get::<Vec<u8>, _>("fingerprint")
            || key.verify_until < expires
        {
            return Err(AuthError::NotConfigured);
        }
    }
    Ok(())
}

pub async fn validate_registry(
    connection: &mut PgConnection,
    keys: Option<&NoticeKeys>,
    now: OffsetDateTime,
) -> Result<(), AuthError> {
    sqlx::query("SELECT pg_advisory_xact_lock(763212905029)")
        .execute(&mut *connection)
        .await?;
    check_registry(connection, keys, now).await?;
    if let Some(keys) = keys {
        for (id, key) in &keys.entries {
            let fingerprint = unsubscribe::fingerprint(key.key.expose())?;
            let saved: Option<Vec<u8>> =
                sqlx::query_scalar("SELECT fingerprint FROM unsubscribe_keys WHERE id=$1")
                    .bind(id)
                    .fetch_optional(&mut *connection)
                    .await?;
            if saved.as_ref().is_some_and(|saved| *saved != fingerprint) {
                return Err(AuthError::NotConfigured);
            }
            sqlx::query("INSERT INTO unsubscribe_keys(id,fingerprint,verify_until) VALUES($1,$2,$3) ON CONFLICT(id) DO UPDATE SET verify_until=GREATEST(unsubscribe_keys.verify_until,EXCLUDED.verify_until)")
                .bind(id).bind(fingerprint).bind(key.verify_until).execute(&mut *connection).await?;
        }
    }
    Ok(())
}

pub async fn startup(
    pool: &PgPool,
    keys: Option<&NoticeKeys>,
    now: OffsetDateTime,
) -> Result<(), AuthError> {
    let mut tx = pool.begin().await?;
    validate_registry(&mut tx, keys, now).await?;
    tx.commit().await?;
    Ok(())
}

/// None means the bounded token store is full. Defer the email without SMTP.
/// The caller keeps a NO KEY UPDATE lock on the account until send completion.
pub async fn issue(
    connection: &mut PgConnection,
    keys: &NoticeKeys,
    user: Uuid,
    purpose: Purpose,
    now: OffsetDateTime,
) -> Result<Option<String>, AuthError> {
    if purpose == Purpose::FriendRecordNotices {
        return Err(AuthError::Invalid);
    }
    validate_registry(connection, Some(keys), now).await?;
    let expires = now
        .checked_add(Duration::days(90))
        .ok_or(AuthError::Unavailable)?;
    let key = keys
        .entries
        .get(&keys.current_id)
        .ok_or(AuthError::NotConfigured)?;
    if key.verify_until < expires {
        return Err(AuthError::NotConfigured);
    }
    ensure(connection, user).await?;
    let current = generation(connection, user, purpose).await?;
    // At most 256 retained rows exist per account/purpose. Only expired links
    // can leave this store; consuming or changing generation does not remove one.
    sqlx::query("DELETE FROM unsubscribe_tokens WHERE nonce_hash IN (SELECT nonce_hash FROM unsubscribe_tokens WHERE user_id=$1 AND purpose=$2 AND expires_at<=$3 ORDER BY expires_at,nonce_hash LIMIT 256)")
        .bind(user).bind(purpose.name()).bind(now).execute(&mut *connection).await?;
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM unsubscribe_tokens WHERE user_id=$1 AND purpose=$2",
    )
    .bind(user)
    .bind(purpose.name())
    .fetch_one(&mut *connection)
    .await?;
    if count >= TOKEN_LIMIT {
        return Ok(None);
    }
    let token = unsubscribe::issue(keys)?;
    sqlx::query("UPDATE unsubscribe_keys SET last_token_expires_at=GREATEST(last_token_expires_at,$2) WHERE id=$1")
        .bind(&keys.current_id).bind(expires).execute(&mut *connection).await?;
    sqlx::query("INSERT INTO unsubscribe_tokens(nonce_hash,user_id,purpose,generation,key_id,issued_at,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(token.nonce_hash).bind(user).bind(purpose.name()).bind(current).bind(&keys.current_id).bind(now).bind(expires).execute(connection).await?;
    Ok(Some(token.token))
}

/// The returned value never identifies whether a token matched an account.
pub async fn consume(
    pool: &PgPool,
    keys: &NoticeKeys,
    token: &str,
    clock: &dyn cogore_common::clock::Clock,
) -> Result<(), AuthError> {
    check_registry(&mut *pool.acquire().await?, Some(keys), clock.now()).await?;
    let checked = unsubscribe::check(keys, token)?;
    let owner: Option<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM unsubscribe_tokens WHERE nonce_hash=$1 AND key_id=$2",
    )
    .bind(&checked.nonce_hash)
    .bind(&checked.key_id)
    .fetch_optional(pool)
    .await?;
    let Some(user) = owner else {
        return Ok(());
    };
    let mut tx = pool.begin().await?;
    let present: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE")
            .bind(user)
            .fetch_optional(&mut *tx)
            .await?;
    if present.is_none() {
        return Ok(());
    }
    let row=sqlx::query("SELECT purpose,generation,expires_at,used_at FROM unsubscribe_tokens WHERE nonce_hash=$1 AND key_id=$2 AND user_id=$3")
        .bind(&checked.nonce_hash).bind(&checked.key_id).bind(user).fetch_optional(&mut *tx).await?;
    let Some(row) = row else {
        return Ok(());
    };
    let now = clock.now();
    if row.get::<Option<OffsetDateTime>, _>("used_at").is_some()
        || row.get::<OffsetDateTime, _>("expires_at") <= now
    {
        return Ok(());
    }
    let purpose = Purpose::parse(&row.get::<String, _>("purpose")).ok_or(AuthError::Internal)?;
    ensure(&mut tx, user).await?;
    if generation(&mut tx, user, purpose).await? != row.get::<i64, _>("generation") {
        return Ok(());
    }
    advance(&mut tx, user, purpose).await?;
    sqlx::query(
        "UPDATE users SET prefs=jsonb_set(prefs,ARRAY[$2::text],'false'::jsonb) WHERE id=$1",
    )
    .bind(user)
    .bind(purpose.preference())
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE unsubscribe_tokens SET used_at=$2 WHERE nonce_hash=$1")
        .bind(checked.nonce_hash)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
