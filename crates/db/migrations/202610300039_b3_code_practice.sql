-- Code practice sessions. The bundle, answers and feedback are player data.
-- The privacy.retention job deletes a session 30 days after it starts; account
-- deletion removes it with the user row.
CREATE TABLE code_sessions (
    id uuid PRIMARY KEY,
    user_id uuid REFERENCES users ON DELETE CASCADE,
    -- SHA-256 of the local guest id. Guests only.
    guest_hash bytea CHECK (octet_length(guest_hash) = 32),
    problem_id text NOT NULL CHECK (problem_id ~ '^[a-z0-9][a-z0-9-]{0,63}$'),
    level text NOT NULL CHECK (level IN ('junior','mid','senior','staff','principal')),
    language text NOT NULL CHECK (char_length(language) BETWEEN 1 AND 32),
    status text NOT NULL DEFAULT 'open'
        CHECK (status IN ('open','received','debrief','grading','done','failed')),
    -- SHA-256 of the upload token. The token works for this session only.
    upload_token_hash bytea NOT NULL UNIQUE CHECK (octet_length(upload_token_hash) = 32),
    created_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    uploaded_at timestamptz,
    -- Kept files and notes after the local filter. The raw upload is never stored.
    bundle jsonb,
    debrief jsonb,
    answers jsonb,
    feedback jsonb,
    error text CHECK (error IN ('budget','limit','provider')),
    updated_at timestamptz NOT NULL,
    CHECK ((user_id IS NULL) <> (guest_hash IS NULL)),
    CHECK ((status = 'failed') = (error IS NOT NULL)),
    CHECK (status = 'open' OR status = 'failed' OR bundle IS NOT NULL)
);
CREATE INDEX code_sessions_user ON code_sessions(user_id, created_at) WHERE user_id IS NOT NULL;
CREATE INDEX code_sessions_created ON code_sessions(created_at);

-- Each code review call carries its session until the session is deleted.
ALTER TABLE llm_calls ADD COLUMN code_session_id uuid REFERENCES code_sessions ON DELETE SET NULL;
CREATE INDEX llm_calls_code_session ON llm_calls(code_session_id) WHERE code_session_id IS NOT NULL;

-- Code review spends its own slice of the daily cap.
ALTER TABLE llm_calls DROP CONSTRAINT llm_calls_budget_purpose_check,
    ADD CONSTRAINT llm_calls_budget_purpose_check
        CHECK (budget_purpose IN ('daily','jev','hints','code_review'));
ALTER TABLE llm_purpose_budget DROP CONSTRAINT llm_purpose_budget_purpose_check,
    ADD CONSTRAINT llm_purpose_budget_purpose_check
        CHECK (purpose IN ('daily','jev','hints','code_review'));
