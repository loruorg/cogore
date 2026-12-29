//! Private acceptance evidence for friend notices. The caller holds all affected
//! account locks in UUID order before source writes. Do not use a caller clock
//! or revision as a substitute for the database's final acceptance order.
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

mod page;
pub use page::{Best, Measure, Page, Target, scan_page};
mod selection;
pub use selection::{Candidate, Metrics, crossing, merge};
pub mod batch;
pub mod current;
pub mod digest;
pub mod display;
pub mod retention;
pub mod visible;

/// Make this the last write stage before transaction commit. Native work,
/// account/source/lease locks, audit, response and job writes must be complete.
/// A later relevant write is rejected by the SQL guard. At most64 changed keys
/// share this revision. A transaction with no relevant changes gets no revision.
/// A worker can then read only its already locked lease row before commit.
pub async fn finalize(
    connection: &mut PgConnection,
    now: OffsetDateTime,
) -> Result<Option<i64>, sqlx::Error> {
    bounds(connection).await?;
    sqlx::query_scalar("SELECT notice_finalize_history($1)")
        .bind(now)
        .fetch_one(connection)
        .await
}

pub async fn bounds(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT set_config('statement_timeout','5s',true),set_config('lock_timeout','2s',true),set_config('work_mem','4MB',true),set_config('temp_file_limit','64MB',true)")
        .execute(connection).await?;
    Ok(())
}

/// Both account locks are already held. New pairs get an identity which the
/// sequence never reuses. Its creation revision is set by the final write call.
pub async fn accept_friendship(
    connection: &mut PgConnection,
    first: Uuid,
    second: Uuid,
    now: OffsetDateTime,
) -> Result<i64, sqlx::Error> {
    let (lower, upper) = (first.min(second), first.max(second));
    let existing: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM friendship_incarnations WHERE lower_user=$1 AND upper_user=$2",
    )
    .bind(lower)
    .bind(upper)
    .fetch_optional(&mut *connection)
    .await?;
    if let Some(existing) = existing {
        return Ok(existing);
    }
    // A legacy one-way row has no incarnation and cannot authorize a notice.
    // Remove it before making a new accepted two-way relationship.
    sqlx::query(
        "DELETE FROM friends WHERE (user_id=$1 AND friend_id=$2) OR (user_id=$2 AND friend_id=$1)",
    )
    .bind(lower)
    .bind(upper)
    .execute(&mut *connection)
    .await?;
    let incarnation = sqlx::query_scalar("INSERT INTO friendship_incarnations(lower_user,upper_user,created_transaction) VALUES($1,$2,pg_current_xact_id()) RETURNING id")
        .bind(lower).bind(upper).fetch_one(&mut *connection).await?;
    sqlx::query("INSERT INTO friends(user_id,friend_id,created_at,notice_incarnation) VALUES($1,$2,$3,$4),($2,$1,$3,$4)")
        .bind(lower).bind(upper).bind(now).bind(incarnation).execute(connection).await?;
    Ok(incarnation)
}

/// Both account locks are already held. Removal retires the old identity; a
/// later acceptance at the same wall-clock time still gets a different one.
pub async fn remove_friendship(
    connection: &mut PgConnection,
    first: Uuid,
    second: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM friends WHERE (user_id=$1 AND friend_id=$2) OR (user_id=$2 AND friend_id=$1)",
    )
    .bind(first)
    .bind(second)
    .execute(&mut *connection)
    .await?;
    sqlx::query("DELETE FROM friendship_incarnations WHERE lower_user=LEAST($1::uuid,$2::uuid) AND upper_user=GREATEST($1::uuid,$2::uuid)")
        .bind(first).bind(second).execute(connection).await?;
    Ok(())
}

/// Use only in the real due-account deletion transaction. The deferred history
/// guard rejects this cleanup if that transaction does not delete the account.
/// Do not clear a deletion request or change its original request/due times.
pub async fn before_account_delete(
    connection: &mut PgConnection,
    user: Uuid,
) -> Result<(), sqlx::Error> {
    bounds(connection).await?;
    sqlx::query("UPDATE notice_record_sources SET friend_cursor=recipient_id,recipient_id=NULL,recipient_incarnation=NULL,recipient_record_generation=NULL,recipient_digest_generation=NULL,recipient_bucket=NULL,recipient_cursor=NULL,recipient_best=NULL WHERE recipient_id=$1")
        .bind(user).execute(&mut *connection).await?;
    sqlx::query("DELETE FROM notice_record_refs WHERE peer_id=$1 OR user_id=$1")
        .bind(user)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM notice_record_decisions WHERE recipient_id=$1 OR source_run_id IN (SELECT source_run_id FROM notice_record_sources WHERE user_id=$1)")
        .bind(user).execute(&mut *connection).await?;
    sqlx::query("DELETE FROM notice_record_sources WHERE user_id=$1")
        .bind(user)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM notice_run_history WHERE user_id=$1")
        .bind(user)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM notice_evaluation_history WHERE user_id=$1")
        .bind(user)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM notice_run_pending WHERE user_id=$1")
        .bind(user)
        .execute(&mut *connection)
        .await?;
    sqlx::query("DELETE FROM notice_evaluation_pending WHERE user_id=$1")
        .bind(user)
        .execute(connection)
        .await?;
    Ok(())
}
