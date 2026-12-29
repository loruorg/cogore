CREATE TABLE room_invites (
    token_hash bytea PRIMARY KEY,
    room_id text NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    role text NOT NULL CHECK (role IN ('editor','viewer')),
    created_by uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL
);
CREATE INDEX room_invites_expiry ON room_invites(expires_at);
CREATE TABLE room_runs (
    room_id text PRIMARY KEY REFERENCES rooms(id) ON DELETE CASCADE,
    run_id uuid NOT NULL,
    level_ref text NOT NULL,
    input jsonb NOT NULL,
    board_hash text NOT NULL,
    tick integer NOT NULL CHECK (tick>=0),
    speed double precision NOT NULL CHECK (speed>0 AND speed<=8),
    status text NOT NULL CHECK(status IN ('running','paused','complete')),
    started_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL,
    report jsonb,
    revision bigint NOT NULL DEFAULT 0
);
