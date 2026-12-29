-- Study data of an account (PLAN B5.6). Cards and notes hold player text. The API checks
-- each value first, because Postgres logs the full row when a check fails.
CREATE TABLE study_state (
    user_id uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    -- The last revision. Its row lock orders the writes of one account.
    rev bigint NOT NULL DEFAULT 0 CHECK (rev >= 0),
    -- Items that are not deleted.
    live integer NOT NULL DEFAULT 0 CHECK (live >= 0),
    -- The sum of their value_bytes.
    bytes integer NOT NULL DEFAULT 0 CHECK (bytes >= 0),
    -- The last "delete all": cursors below wiped_rev end, and older items lose.
    -- The privacy.retention job clears wiped_at after 90 days.
    wiped_rev bigint NOT NULL DEFAULT 0 CHECK (wiped_rev BETWEEN 0 AND rev),
    wiped_at timestamptz CHECK (isfinite(wiped_at))
);
CREATE INDEX study_state_wiped ON study_state(wiped_at) WHERE wiped_at IS NOT NULL;

CREATE TABLE study_items (
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    kind text NOT NULL CHECK (kind IN ('lesson','card','answer','setting','note','round')),
    key text NOT NULL CHECK (key ~ '^[A-Za-z0-9][A-Za-z0-9._:/-]{0,159}$'),
    -- NULL is a deleted item. The privacy.retention job removes it after 90 days.
    value jsonb CHECK (jsonb_typeof(value) = 'object'),
    -- The size of the value as compact JSON text. 0 when deleted.
    value_bytes integer NOT NULL CHECK (value_bytes >= 0),
    -- The device time of the change, never later than the server time.
    updated_at timestamptz NOT NULL CHECK (isfinite(updated_at)),
    -- SHA-256 of the value. It decides between two changes with the same time.
    value_hash bytea NOT NULL CHECK (octet_length(value_hash) = 32),
    rev bigint NOT NULL CHECK (rev > 0),
    -- The server time of the change.
    changed_at timestamptz NOT NULL CHECK (isfinite(changed_at)),
    PRIMARY KEY (user_id, kind, key),
    CHECK ((value IS NULL) = (value_bytes = 0))
);
CREATE UNIQUE INDEX study_items_rev ON study_items(user_id, rev);
CREATE INDEX study_items_deleted ON study_items(changed_at) WHERE value IS NULL;
