-- Accounts are only for people 16 or older. Keep only the time of the answer, no birth
-- date. Accounts made before this rule have no row. A separate table keeps this
-- migration off the users table lock, and the row goes with the account.
CREATE TABLE age_confirmations (
    user_id uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    confirmed_at timestamptz NOT NULL CHECK (isfinite(confirmed_at))
);

-- The privacy retention job removes old rows by time. These indexes keep each page small.
CREATE INDEX jobs_retention ON jobs(run_at, id) WHERE status IN ('done', 'failed');
CREATE INDEX feedback_retention ON feedback(created_at, id);
CREATE INDEX moderation_flags_retention ON moderation_flags(resolved_at, id)
    WHERE resolved_at IS NOT NULL;
CREATE INDEX run_idempotency_retention ON run_idempotency(created_at);
CREATE INDEX room_messages_retention ON room_messages(created_at, id);
CREATE INDEX retention_notices_age ON retention_notices(created_at, user_id);
