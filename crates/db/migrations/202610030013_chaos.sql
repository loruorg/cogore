ALTER TABLE duels ADD COLUMN chaos_started_at timestamptz;
ALTER TABLE duels ADD COLUMN chaos_ends_at timestamptz;
ALTER TABLE duel_players ADD COLUMN chaos_edits integer NOT NULL DEFAULT 0 CHECK(chaos_edits>=0);
ALTER TABLE duel_players ADD COLUMN slo_seconds double precision NOT NULL DEFAULT 0 CHECK(slo_seconds>=0 AND slo_seconds<=60.001);
CREATE TABLE duel_chaos_cards (
    id uuid PRIMARY KEY,
    duel_id uuid NOT NULL REFERENCES duels(id) ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    target_user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind text NOT NULL CHECK(kind IN ('kill_zone','spike_traffic','link_latency200ms')),
    allowed_targets jsonb NOT NULL,
    used_at timestamptz,
    target_id text,
    event jsonb,
    UNIQUE(duel_id,user_id,kind),
    CHECK(user_id<>target_user_id),
    CHECK((used_at IS NULL AND target_id IS NULL AND event IS NULL) OR (used_at IS NOT NULL AND target_id IS NOT NULL AND event IS NOT NULL))
);
CREATE INDEX duel_chaos_cards_replay ON duel_chaos_cards(duel_id,target_user_id,used_at,id);
