ALTER TABLE duels ADD COLUMN mode text NOT NULL DEFAULT 'live' CHECK(mode IN ('live','chaos'));
ALTER TABLE duels ADD COLUMN created_at timestamptz NOT NULL DEFAULT now();
ALTER TABLE duels ADD COLUMN practice_seed text NOT NULL DEFAULT '1';
ALTER TABLE duels ADD COLUMN level_spec jsonb NOT NULL DEFAULT '{}';
ALTER TABLE duels ADD COLUMN par jsonb NOT NULL DEFAULT '{}';
ALTER TABLE duels ADD COLUMN content_version text NOT NULL DEFAULT '';
ALTER TABLE duels ADD COLUMN core_key text;
ALTER TABLE duels ADD COLUMN rating_status text NOT NULL DEFAULT 'pending' CHECK(rating_status IN ('pending','review','rated','unranked'));
ALTER TABLE duels ADD COLUMN judged_at timestamptz;
ALTER TABLE duels ADD COLUMN review_required boolean NOT NULL DEFAULT false;
ALTER TABLE duel_players ADD COLUMN board_id text REFERENCES boards(id) ON DELETE SET NULL;
ALTER TABLE duel_players ADD COLUMN initial_update bytea;
ALTER TABLE duel_players ADD COLUMN is_ghost boolean NOT NULL DEFAULT false;
ALTER TABLE duel_players ADD COLUMN ghost_run_id uuid REFERENCES runs(id) ON DELETE SET NULL;
ALTER TABLE duel_players ADD COLUMN rd_before double precision NOT NULL DEFAULT 350;
ALTER TABLE duel_players ADD COLUMN vol_before double precision NOT NULL DEFAULT 0.06;
ALTER TABLE duel_players ADD COLUMN submitted_at timestamptz;
ALTER TABLE duel_players ADD COLUMN final_board jsonb;
ALTER TABLE duel_players ADD COLUMN practice_report jsonb;
ALTER TABLE duel_players ADD COLUMN report_hash text;
ALTER TABLE duel_players ADD COLUMN invalid_reason text;
ALTER TABLE duel_players ADD COLUMN update_bytes bigint NOT NULL DEFAULT 0 CHECK(update_bytes>=0);
ALTER TABLE duel_players ADD COLUMN review_required boolean NOT NULL DEFAULT false;
CREATE UNIQUE INDEX duel_player_board ON duel_players(board_id) WHERE board_id IS NOT NULL;
ALTER TABLE runs ADD COLUMN duel_id uuid REFERENCES duels(id) ON DELETE SET NULL;
CREATE INDEX runs_duel ON runs(duel_id,user_id);
CREATE TABLE duel_queue (
    user_id uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    id uuid NOT NULL UNIQUE,
    session_id uuid NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    mode text NOT NULL CHECK(mode IN ('live','chaos')),
    rating double precision NOT NULL,
    queued_at timestamptz NOT NULL,
    last_seen_at timestamptz NOT NULL,
    duel_id uuid REFERENCES duels(id) ON DELETE SET NULL
);
CREATE INDEX duel_queue_wait ON duel_queue(mode,queued_at) WHERE duel_id IS NULL;
CREATE TABLE duel_tickets (
    token_hash bytea PRIMARY KEY,
    queue_id uuid NOT NULL REFERENCES duel_queue(id) ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    session_id uuid NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    expires_at timestamptz NOT NULL
);
CREATE INDEX duel_ticket_expiry ON duel_tickets(expires_at);
CREATE TABLE duel_ghost_offers (
    id uuid PRIMARY KEY,
    queue_id uuid NOT NULL UNIQUE REFERENCES duel_queue(id) ON DELETE CASCADE,
    source_duel uuid NOT NULL REFERENCES duels(id) ON DELETE CASCADE,
    source_user uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    run_id uuid NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    rating double precision NOT NULL,
    expires_at timestamptz NOT NULL
);
-- This proof log is independent of Redis snapshot compaction.
CREATE TABLE duel_updates (
    seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    duel_id uuid NOT NULL REFERENCES duels(id) ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    board_id text NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
    update_hash bytea NOT NULL,
    update_data bytea NOT NULL CHECK(octet_length(update_data)<=262144),
    received_at timestamptz NOT NULL,
    part_count integer NOT NULL CHECK(part_count BETWEEN 0 AND 500),
    UNIQUE(board_id,update_hash)
);
CREATE INDEX duel_updates_replay ON duel_updates(duel_id,user_id,seq);
ALTER TABLE duel_updates ADD COLUMN physics_changed boolean NOT NULL DEFAULT true;
CREATE TABLE duel_meters (
    seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    duel_id uuid NOT NULL REFERENCES duels(id) ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    received_at timestamptz NOT NULL,
    through_seq bigint NOT NULL,
    report jsonb NOT NULL
);
CREATE INDEX duel_meters_replay ON duel_meters(duel_id,user_id,seq);
