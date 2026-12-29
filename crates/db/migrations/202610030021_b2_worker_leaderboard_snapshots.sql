-- Cache generations are allocated under a scope lock. They never wrap or reset.
CREATE SEQUENCE worker_cache_generation AS bigint MINVALUE 1 MAXVALUE 9223372036854775807 NO CYCLE;

CREATE TABLE leaderboard_snapshot_sets (
    scope text PRIMARY KEY CHECK (octet_length(scope) BETWEEN 1 AND 512),
    captured_at timestamptz NOT NULL,
    source_version text NOT NULL CHECK (octet_length(source_version) BETWEEN 1 AND 128),
    generation bigint NOT NULL CHECK (generation > 0),
    entry_count integer NOT NULL CHECK (entry_count BETWEEN 0 AND 1000)
);
CREATE TABLE leaderboard_snapshot_entries (
    scope text NOT NULL REFERENCES leaderboard_snapshot_sets(scope) ON DELETE CASCADE,
    rank integer NOT NULL CHECK (rank BETWEEN 1 AND 1000),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    score double precision NOT NULL CHECK (score > '-Infinity'::float8 AND score < 'Infinity'::float8),
    run_id uuid REFERENCES runs(id) ON DELETE SET NULL,
    PRIMARY KEY(scope, rank),
    UNIQUE(scope, user_id)
);
