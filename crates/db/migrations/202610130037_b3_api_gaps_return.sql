-- RET-08: equal Daily scores share a rank. Rule 2 cohorts store rank() values, so
-- many candidates can have the same rank. Rule 1 cohorts keep their stored rows.
ALTER TABLE daily_mark_candidates DROP CONSTRAINT daily_mark_candidates_n_rank_key;
CREATE INDEX daily_mark_candidates_page ON daily_mark_candidates(n, rank, user_id);
ALTER TABLE daily_mark_cohorts DROP CONSTRAINT daily_mark_cohorts_rule_version_check;
ALTER TABLE daily_mark_cohorts ADD CONSTRAINT daily_mark_cohorts_rule_version_check
    CHECK (rule_version IN (1, 2));

-- RET-02: freezes that covered the gap before the last Daily pass.
ALTER TABLE daily_streaks ADD COLUMN last_gap_freezes smallint NOT NULL DEFAULT 0
    CHECK (last_gap_freezes BETWEEN 0 AND 2);

-- RET-04: spaced repetition per concept id. Stability is in days (3 to 180).
-- A review pass multiplies it by 2.5; a failed review halves it.
CREATE TABLE concept_memory (
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    concept_id text NOT NULL CHECK (concept_id ~ '^[a-z0-9][a-z0-9._-]{0,95}$'),
    stability_days double precision NOT NULL CHECK (stability_days BETWEEN 3 AND 180),
    last_pass_at timestamptz NOT NULL CHECK (isfinite(last_pass_at)),
    reviews integer NOT NULL DEFAULT 0 CHECK (reviews >= 0),
    lapses integer NOT NULL DEFAULT 0 CHECK (lapses >= 0),
    updated_at timestamptz NOT NULL CHECK (isfinite(updated_at)),
    PRIMARY KEY (user_id, concept_id)
);
