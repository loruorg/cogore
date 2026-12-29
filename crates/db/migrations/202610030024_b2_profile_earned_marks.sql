-- Historical awards have four fixed kinds. Private evidence never enters an API response.
CREATE TABLE user_marks (
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    mark_id text NOT NULL CHECK (mark_id IN (
        'first-three-star-world', 'thirty-day-streak',
        'hundred-duel-wins', 'daily-top-one-percent'
    )),
    earned_at timestamptz NOT NULL CHECK (isfinite(earned_at)),
    evidence jsonb NOT NULL CHECK (
        jsonb_typeof(evidence) = 'object'
        AND octet_length(evidence::text) BETWEEN 2 AND 8192
    ),
    PRIMARY KEY (user_id, mark_id)
);

-- An old build deadline is not a result acceptance time. Keep legacy NULLs.
ALTER TABLE duels ADD COLUMN settled_at timestamptz
    CHECK (settled_at IS NULL OR (isfinite(settled_at) AND rating_status = 'rated'));

-- Only a full UTC date protected from its start has an exact automatic cohort.
-- Migration-day and older data require explicit reviewed backfill.
INSERT INTO feature_flags(key,value)
VALUES ('marks.daily.starts_on',to_jsonb(((CURRENT_TIMESTAMP AT TIME ZONE 'UTC')::date + 1)::text));

CREATE FUNCTION protect_daily_mark_cutoff() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.key='marks.daily.starts_on'
       OR (TG_OP='UPDATE' AND NEW.key='marks.daily.starts_on') THEN
        RAISE EXCEPTION 'The Daily mark cutoff is stored once'
            USING ERRCODE='23514', CONSTRAINT='daily_mark_cutoff_immutable';
    END IF;
    IF TG_OP='DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER feature_flags_daily_mark_cutoff BEFORE UPDATE OR DELETE ON feature_flags
FOR EACH ROW EXECUTE FUNCTION protect_daily_mark_cutoff();

CREATE TABLE daily_mark_cohorts (
    n integer PRIMARY KEY REFERENCES daily_levels(n),
    closed_at timestamptz NOT NULL CHECK (isfinite(closed_at)),
    participant_count bigint NOT NULL CHECK (participant_count >= 0),
    finalized_at timestamptz NOT NULL CHECK (isfinite(finalized_at)),
    rule_version integer NOT NULL CHECK (rule_version = 1)
);
CREATE TABLE daily_mark_candidates (
    n integer NOT NULL REFERENCES daily_mark_cohorts(n),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    rank bigint NOT NULL CHECK (rank > 0),
    run_id uuid NOT NULL REFERENCES runs(id),
    score integer NOT NULL,
    submitted_at timestamptz NOT NULL CHECK (isfinite(submitted_at)),
    PRIMARY KEY (n,user_id),
    UNIQUE (n,rank)
);

CREATE FUNCTION reject_daily_mark_snapshot_update() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'A closed Daily mark snapshot is immutable'
        USING ERRCODE='23514', CONSTRAINT='daily_mark_snapshot_immutable';
END
$$;
CREATE TRIGGER daily_mark_cohorts_immutable BEFORE UPDATE OR DELETE ON daily_mark_cohorts
FOR EACH ROW EXECUTE FUNCTION reject_daily_mark_snapshot_update();
CREATE TRIGGER daily_mark_candidates_immutable BEFORE UPDATE ON daily_mark_candidates
FOR EACH ROW EXECUTE FUNCTION reject_daily_mark_snapshot_update();

-- Also fence an old worker that does not yet know the close/deletion protocol.
CREATE FUNCTION require_daily_mark_cohort_before_delete() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE cutoff date;
BEGIN
    SELECT (value #>> '{}')::date INTO cutoff FROM feature_flags
    WHERE key='marks.daily.starts_on';
    IF cutoff IS NULL OR NOT isfinite(cutoff) THEN
        RAISE EXCEPTION 'Daily mark policy is unavailable'
            USING ERRCODE='23514', CONSTRAINT='daily_mark_policy_required';
    END IF;
    IF EXISTS (
        SELECT 1 FROM daily_results r JOIN daily_levels d ON d.n=r.n
        LEFT JOIN daily_mark_cohorts c ON c.n=r.n
        WHERE r.user_id=OLD.id AND d.date>=cutoff AND c.n IS NULL
    ) THEN
        RAISE EXCEPTION 'A Daily cohort must be saved before account deletion'
            USING ERRCODE='23514', CONSTRAINT='daily_mark_cohort_before_delete';
    END IF;
    RETURN OLD;
END
$$;
CREATE TRIGGER users_daily_mark_cohort_guard BEFORE DELETE ON users
FOR EACH ROW EXECUTE FUNCTION require_daily_mark_cohort_before_delete();
