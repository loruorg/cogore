CREATE EXTENSION IF NOT EXISTS citext;

CREATE TABLE users (
    id uuid PRIMARY KEY,
    handle citext NOT NULL UNIQUE CHECK (char_length(handle) BETWEEN 3 AND 24),
    display_name text NOT NULL DEFAULT '' CHECK (char_length(display_name) <= 64),
    email citext UNIQUE,
    email_verified_at timestamptz,
    locale text NOT NULL DEFAULT 'en' CHECK (locale IN ('en','fr','de','zh','ja','es','pt','ko','it','ru','tr')),
    country char(2), avatar_url text,
    role text NOT NULL DEFAULT 'player' CHECK (role IN ('player','admin')),
    rev char(1) NOT NULL DEFAULT 'A' CHECK (rev BETWEEN 'A' AND 'Z'),
    xp bigint NOT NULL DEFAULT 0 CHECK (xp >= 0),
    public_profile boolean NOT NULL DEFAULT false,
    show_on_leaderboards boolean NOT NULL DEFAULT true,
    prefs jsonb NOT NULL DEFAULT '{}',
    created_at timestamptz NOT NULL, deleted_at timestamptz,
    banned_until timestamptz, muted_until timestamptz
);

CREATE TABLE identities (
    id uuid PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    provider text NOT NULL CHECK (provider IN ('email','github')),
    provider_user_id text NOT NULL, provider_login text, email citext,
    email_verified boolean NOT NULL DEFAULT false, created_at timestamptz NOT NULL,
    UNIQUE(provider, provider_user_id)
);
CREATE INDEX identities_user ON identities(user_id);

CREATE TABLE email_codes (
    id uuid PRIMARY KEY, email_hash bytea NOT NULL, email_cipher bytea NOT NULL,
    locale text NOT NULL DEFAULT 'en', code_hmac bytea NOT NULL,
    magic_token_hmac bytea UNIQUE,
    purpose text NOT NULL CHECK (purpose IN ('signin','email_change','step_up','recovery')),
    user_id uuid REFERENCES users ON DELETE CASCADE,
    attempts smallint NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 5),
    created_at timestamptz NOT NULL, expires_at timestamptz NOT NULL,
    consumed_at timestamptz, ip_hash bytea NOT NULL
);
CREATE INDEX email_codes_active ON email_codes(email_hash, purpose, created_at DESC) WHERE consumed_at IS NULL;
CREATE INDEX email_codes_cleanup ON email_codes(expires_at);

CREATE TABLE sessions (
    id uuid PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    token_hash bytea NOT NULL UNIQUE, created_at timestamptz NOT NULL,
    last_seen_at timestamptz NOT NULL, expires_at timestamptz NOT NULL,
    idle_expires_at timestamptz NOT NULL, step_up_until timestamptz,
    mfa_ok boolean NOT NULL DEFAULT false, device_label text NOT NULL DEFAULT 'Browser',
    country char(2), ip_prefix text, user_agent_short text
);
CREATE INDEX sessions_user ON sessions(user_id);
CREATE INDEX sessions_cleanup ON sessions(expires_at, idle_expires_at);

CREATE TABLE pending_mfa (
    token_hash bytea PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    expires_at timestamptz NOT NULL, consumed_at timestamptz,
    device_label text NOT NULL, country char(2), ip_hash bytea NOT NULL
);
CREATE TABLE totp_secrets (
    user_id uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    secret_enc bytea NOT NULL, confirmed_at timestamptz, last_used_step bigint
);
CREATE TABLE passkeys (
    id uuid PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    credential_id bytea NOT NULL UNIQUE, passkey_json jsonb NOT NULL,
    name text NOT NULL, created_at timestamptz NOT NULL, last_used_at timestamptz
);
CREATE INDEX passkeys_user ON passkeys(user_id);
CREATE TABLE recovery_codes (
    id uuid PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    code_hash text NOT NULL, used_at timestamptz
);
CREATE INDEX recovery_codes_user ON recovery_codes(user_id) WHERE used_at IS NULL;
CREATE TABLE auth_flows (
    token_hash bytea PRIMARY KEY, kind text NOT NULL,
    user_id uuid REFERENCES users ON DELETE CASCADE,
    state jsonb NOT NULL, expires_at timestamptz NOT NULL, consumed_at timestamptz
);
CREATE TABLE account_recovery (
    id uuid PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    token_hash bytea NOT NULL UNIQUE, cancel_token_hash bytea NOT NULL UNIQUE,
    started_at timestamptz NOT NULL, eligible_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL, completed_at timestamptz, cancelled_at timestamptz
);
CREATE UNIQUE INDEX account_recovery_active ON account_recovery(user_id) WHERE completed_at IS NULL AND cancelled_at IS NULL;

CREATE TABLE audit_log (
    id uuid PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    kind text NOT NULL, meta jsonb NOT NULL DEFAULT '{}', ip_hash bytea,
    created_at timestamptz NOT NULL
);
CREATE INDEX audit_log_user_time ON audit_log(user_id, created_at DESC, id);

CREATE TABLE progress (
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, level_ref text NOT NULL,
    best_report jsonb NOT NULL, stars smallint NOT NULL CHECK (stars BETWEEN 0 AND 3),
    best_cost double precision NOT NULL, best_p99 double precision NOT NULL,
    best_parts integer NOT NULL, attempts integer NOT NULL DEFAULT 1 CHECK (attempts >= 0),
    first_pass_at timestamptz, updated_at timestamptz NOT NULL,
    verified boolean NOT NULL DEFAULT false,
    PRIMARY KEY(user_id, level_ref)
);
CREATE TABLE runs (
    id uuid PRIMARY KEY, user_id uuid REFERENCES users ON DELETE SET NULL,
    level_ref text NOT NULL, mode text NOT NULL CHECK (mode IN ('practice','ranked','daily','duel')),
    board_hash text NOT NULL, board_key text, board jsonb,
    seed text NOT NULL CHECK (seed ~ '^(0|[1-9][0-9]{0,19})$'), sim_version text NOT NULL,
    report jsonb NOT NULL, client_report jsonb NOT NULL, score integer NOT NULL,
    verified boolean NOT NULL, duration_ms bigint NOT NULL,
    edit_log jsonb, answer jsonb, checkpoints jsonb NOT NULL DEFAULT '[]', lab jsonb,
    hint_tier smallint NOT NULL DEFAULT 0 CHECK (hint_tier BETWEEN 0 AND 3),
    created_at timestamptz NOT NULL, CHECK (board IS NOT NULL OR board_key IS NOT NULL)
);
CREATE INDEX runs_level_score ON runs(level_ref, score DESC, created_at) WHERE verified;
CREATE INDEX runs_user_time ON runs(user_id, created_at DESC);
CREATE INDEX runs_board_hash ON runs(level_ref, board_hash) WHERE verified;
CREATE TABLE daily_levels (
    n integer PRIMARY KEY, date date NOT NULL UNIQUE,
    status text NOT NULL CHECK (status IN ('draft','validated','ready','published','failed')),
    level_spec jsonb NOT NULL, texts jsonb NOT NULL DEFAULT '{}', gen_meta jsonb NOT NULL DEFAULT '{}',
    source text NOT NULL CHECK (source IN ('llm','reserve','manual'))
);
CREATE TABLE daily_results (
    n integer NOT NULL REFERENCES daily_levels, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    run_id uuid NOT NULL REFERENCES runs, score integer NOT NULL, created_at timestamptz NOT NULL,
    PRIMARY KEY(n, user_id)
);
CREATE TABLE level_stats (
    level_ref text NOT NULL, metric text NOT NULL, bucket integer NOT NULL,
    count bigint NOT NULL CHECK (count >= 0), PRIMARY KEY(level_ref, metric, bucket)
);
CREATE TABLE ratings (
    user_id uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    rating double precision NOT NULL DEFAULT 1500, rd double precision NOT NULL DEFAULT 350,
    vol double precision NOT NULL DEFAULT 0.06, games integer NOT NULL DEFAULT 0,
    updated_at timestamptz NOT NULL
);
CREATE TABLE duels (
    id uuid PRIMARY KEY, level_ref text NOT NULL, seed text NOT NULL, status text NOT NULL,
    started_at timestamptz, ends_at timestamptz, winner_id uuid REFERENCES users ON DELETE SET NULL,
    is_ghost boolean NOT NULL DEFAULT false
);
CREATE TABLE duel_players (
    duel_id uuid NOT NULL REFERENCES duels ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    run_id uuid REFERENCES runs, score integer, rating_before double precision NOT NULL,
    rating_after double precision, PRIMARY KEY(duel_id,user_id)
);
CREATE TABLE boards (
    id text PRIMARY KEY CHECK (id ~ '^[0-9A-Za-z]{12}$'),
    owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    title text NOT NULL, level_ref text,
    kind text NOT NULL CHECK (kind IN ('sandbox','level','room','duel')),
    r2_key text, size_bytes bigint NOT NULL DEFAULT 0 CHECK (size_bytes BETWEEN 0 AND 2097152),
    updated_at timestamptz NOT NULL, deleted_at timestamptz
);
CREATE INDEX boards_owner ON boards(owner_id, updated_at DESC) WHERE deleted_at IS NULL;
CREATE TABLE rooms (
    id text PRIMARY KEY CHECK (id ~ '^[0-9A-Za-z]{12}$'),
    owner_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    board_id text NOT NULL REFERENCES boards ON DELETE CASCADE,
    title text NOT NULL, invite_code text NOT NULL UNIQUE,
    max_members smallint NOT NULL DEFAULT 8 CHECK (max_members BETWEEN 2 AND 8),
    driver_id uuid REFERENCES users ON DELETE SET NULL,
    created_at timestamptz NOT NULL, closed_at timestamptz
);
CREATE TABLE room_members (
    room_id text NOT NULL REFERENCES rooms ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    role text NOT NULL CHECK (role IN ('owner','editor','viewer')), PRIMARY KEY(room_id,user_id)
);
CREATE TABLE room_messages (
    id uuid PRIMARY KEY, room_id text NOT NULL REFERENCES rooms ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    text text NOT NULL CHECK (char_length(text) BETWEEN 1 AND 2000),
    status text NOT NULL CHECK (status IN ('ok','hidden')), created_at timestamptz NOT NULL
);
CREATE INDEX room_messages_history ON room_messages(room_id, created_at DESC, id);
CREATE TABLE shares (
    id text PRIMARY KEY CHECK (id ~ '^[0-9A-Za-z]{12}$'),
    kind text NOT NULL CHECK (kind IN ('run','board','profile')),
    ref_id text NOT NULL, owner_id uuid REFERENCES users ON DELETE SET NULL,
    snapshot jsonb, theme text NOT NULL DEFAULT 'oxblood', og_key text,
    created_at timestamptz NOT NULL
);
CREATE TABLE friend_requests (
    id uuid PRIMARY KEY, sender_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    recipient_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    created_at timestamptz NOT NULL, CHECK (sender_id <> recipient_id), UNIQUE(sender_id,recipient_id)
);
CREATE TABLE friends (
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    friend_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    created_at timestamptz NOT NULL, CHECK(user_id <> friend_id), PRIMARY KEY(user_id,friend_id)
);
CREATE TABLE leagues (
    id uuid PRIMARY KEY, tier smallint NOT NULL CHECK(tier BETWEEN 0 AND 7),
    starts_at timestamptz NOT NULL, ends_at timestamptz NOT NULL
);
CREATE TABLE league_members (
    league_id uuid NOT NULL REFERENCES leagues ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE, xp bigint NOT NULL DEFAULT 0,
    movement text NOT NULL DEFAULT 'pending', PRIMARY KEY(league_id,user_id)
);
CREATE TABLE user_levels (
    id text PRIMARY KEY CHECK(id ~ '^[0-9A-Za-z]{12}$'),
    owner_id uuid REFERENCES users ON DELETE CASCADE, review_token_hash bytea NOT NULL UNIQUE,
    spec jsonb NOT NULL, texts jsonb NOT NULL, reference_board jsonb NOT NULL, naive_board jsonb NOT NULL,
    status text NOT NULL CHECK(status IN ('pending','published','rejected')),
    issues jsonb NOT NULL DEFAULT '[]', par jsonb, created_at timestamptz NOT NULL
);
CREATE TABLE feedback (
    id uuid PRIMARY KEY, user_id uuid REFERENCES users ON DELETE SET NULL,
    kind text NOT NULL, text text NOT NULL, context jsonb NOT NULL DEFAULT '{}',
    triage jsonb, status text NOT NULL DEFAULT 'new', created_at timestamptz NOT NULL
);
CREATE TABLE moderation_flags (
    id uuid PRIMARY KEY, reporter_id uuid REFERENCES users ON DELETE SET NULL,
    subject_kind text NOT NULL, subject_id text NOT NULL, reason text NOT NULL,
    scores jsonb NOT NULL DEFAULT '{}', status text NOT NULL DEFAULT 'new', created_at timestamptz NOT NULL
);
CREATE TABLE llm_calls (
    id uuid PRIMARY KEY, purpose text NOT NULL, model text NOT NULL,
    input_tokens bigint NOT NULL, output_tokens bigint NOT NULL, cost_usd numeric NOT NULL,
    latency_ms integer NOT NULL, ok boolean NOT NULL, created_at timestamptz NOT NULL
);
CREATE TABLE jobs (
    id uuid PRIMARY KEY, kind text NOT NULL, payload jsonb NOT NULL,
    run_at timestamptz NOT NULL, attempts integer NOT NULL DEFAULT 0,
    max_attempts integer NOT NULL DEFAULT 4, locked_until timestamptz,
    status text NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','running','done','failed')),
    last_error text, dedupe_key text UNIQUE
);
CREATE INDEX jobs_claim ON jobs(run_at, id) WHERE status IN ('pending','running');
CREATE TABLE feature_flags (key text PRIMARY KEY, value jsonb NOT NULL);
CREATE TABLE push_subscriptions (
    id uuid PRIMARY KEY, user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    endpoint text NOT NULL UNIQUE, keys jsonb NOT NULL, expires_at timestamptz,
    created_at timestamptz NOT NULL
);
