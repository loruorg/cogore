ALTER TABLE pending_mfa ADD COLUMN attempts smallint NOT NULL DEFAULT 0 CHECK(attempts BETWEEN 0 AND 5);
CREATE INDEX pending_mfa_active_user ON pending_mfa(user_id,expires_at) WHERE consumed_at IS NULL;
