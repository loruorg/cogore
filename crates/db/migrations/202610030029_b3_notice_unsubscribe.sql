-- RET-05a/05c only. Existing preferences, sent mail, balances and awards stay intact.
CREATE TABLE retention_notice_state (
    user_id uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    daily_reminder_generation bigint NOT NULL DEFAULT 0 CHECK (daily_reminder_generation >= 0),
    friend_record_generation bigint NOT NULL DEFAULT 0 CHECK (friend_record_generation >= 0),
    friend_digest_generation bigint NOT NULL DEFAULT 0 CHECK (friend_digest_generation >= 0)
);

-- The fingerprint is not a secret. An ID can never refer to a different key.
CREATE TABLE unsubscribe_keys (
    id text PRIMARY KEY CHECK (id ~ '^[A-Za-z0-9_-]{1,16}$'),
    fingerprint bytea NOT NULL CHECK (octet_length(fingerprint) = 32),
    verify_until timestamptz NOT NULL CHECK (isfinite(verify_until)),
    last_token_expires_at timestamptz CHECK (isfinite(last_token_expires_at)),
    CHECK (last_token_expires_at IS NULL OR last_token_expires_at <= verify_until)
);
CREATE FUNCTION unsubscribe_key_identity() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' OR NEW.id IS DISTINCT FROM OLD.id OR NEW.fingerprint IS DISTINCT FROM OLD.fingerprint
       OR NEW.verify_until < OLD.verify_until
       OR (OLD.last_token_expires_at IS NOT NULL AND
           (NEW.last_token_expires_at IS NULL OR NEW.last_token_expires_at < OLD.last_token_expires_at)) THEN
        RAISE EXCEPTION 'unsubscribe key identity and issued expiry cannot be removed or reduced';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER unsubscribe_key_identity_guard BEFORE UPDATE OR DELETE ON unsubscribe_keys
FOR EACH ROW EXECUTE FUNCTION unsubscribe_key_identity();
CREATE INDEX unsubscribe_keys_active_expiry ON unsubscribe_keys(last_token_expires_at);

CREATE TABLE unsubscribe_tokens (
    nonce_hash bytea PRIMARY KEY CHECK (octet_length(nonce_hash) = 32),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    purpose text NOT NULL CHECK (purpose IN ('dailyReminder', 'friendDigest')),
    generation bigint NOT NULL CHECK (generation >= 0),
    key_id text NOT NULL REFERENCES unsubscribe_keys(id),
    issued_at timestamptz NOT NULL CHECK (isfinite(issued_at)),
    expires_at timestamptz NOT NULL CHECK (isfinite(expires_at) AND expires_at = issued_at + INTERVAL '2160 hours'),
    used_at timestamptz CHECK (isfinite(used_at) AND used_at >= issued_at)
);
CREATE INDEX unsubscribe_tokens_account_purpose ON unsubscribe_tokens(user_id, purpose, expires_at, nonce_hash);
