-- The isolated 20,000-row plan reduces a full scan to the account's 100 rows.
CREATE INDEX duel_players_reward_history ON duel_players(user_id,duel_id);

CREATE TABLE duel_reward_policy (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    rule_version integer NOT NULL CHECK (rule_version = 1),
    activated_at timestamptz NOT NULL CHECK (isfinite(activated_at))
);

CREATE FUNCTION immutable_duel_reward_policy() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'The duel reward policy is stored once'
        USING ERRCODE='23514', CONSTRAINT='duel_reward_policy_immutable';
END
$$;
CREATE TRIGGER duel_reward_policy_immutable BEFORE UPDATE OR DELETE ON duel_reward_policy
FOR EACH ROW EXECUTE FUNCTION immutable_duel_reward_policy();

CREATE TABLE duel_reward_activation (
    user_id uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    rule_version integer NOT NULL CHECK (rule_version = 1),
    cursor_time timestamptz CHECK (cursor_time IS NULL OR isfinite(cursor_time)),
    cursor_id uuid,
    imported bigint NOT NULL DEFAULT 0 CHECK (imported >= 0),
    paid_ghosts smallint NOT NULL DEFAULT 0 CHECK (paid_ghosts BETWEEN 0 AND 2),
    unknown_time boolean NOT NULL,
    complete boolean NOT NULL DEFAULT false,
    CHECK ((cursor_time IS NULL) = (cursor_id IS NULL))
);

CREATE TABLE duel_reward_events (
    duel_id uuid NOT NULL REFERENCES duels(id),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    rule_version integer NOT NULL CHECK (rule_version = 1),
    settled_at timestamptz NOT NULL CHECK (isfinite(settled_at)),
    utc_date date NOT NULL,
    opponent_id uuid REFERENCES users(id) ON DELETE SET NULL,
    ghost_match boolean NOT NULL,
    result text NOT NULL CHECK (result IN ('win','loss','draw')),
    daily_ordinal bigint CHECK (daily_ordinal > 0),
    paid_ghost_ordinal smallint CHECK (paid_ghost_ordinal BETWEEN 1 AND 2),
    xp_delta smallint NOT NULL CHECK (xp_delta IN (0,10,40)),
    counted_win boolean NOT NULL,
    reason text NOT NULL CHECK (reason IN (
        'eligible','dayCap','ghostCap','historicalCountOnly','evidenceMissing'
    )),
    PRIMARY KEY (duel_id,user_id),
    UNIQUE (user_id,utc_date,daily_ordinal),
    UNIQUE (user_id,utc_date,paid_ghost_ordinal),
    CHECK (utc_date = (settled_at AT TIME ZONE 'UTC')::date),
    CHECK ((daily_ordinal IS NULL) = (reason = 'evidenceMissing')),
    CHECK (paid_ghost_ordinal IS NULL OR ghost_match),
    CHECK ((reason = 'eligible') = (xp_delta > 0)),
    CHECK (xp_delta <> 40 OR result = 'win'),
    CHECK (xp_delta <> 10 OR result IN ('loss','draw')),
    CHECK (NOT counted_win OR (NOT ghost_match AND result = 'win'))
);

-- Foreign-key peer removal may clear only opponent_id. An award can never pay
-- later, move dates, or lose its private cap evidence when its peer is deleted.
CREATE FUNCTION immutable_duel_reward_event() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF (to_jsonb(NEW) - 'opponent_id') IS DISTINCT FROM (to_jsonb(OLD) - 'opponent_id')
       OR (NEW.opponent_id IS DISTINCT FROM OLD.opponent_id AND NEW.opponent_id IS NOT NULL) THEN
        RAISE EXCEPTION 'The duel reward event is immutable'
            USING ERRCODE='23514', CONSTRAINT='duel_reward_event_immutable';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER duel_reward_event_immutable BEFORE UPDATE ON duel_reward_events
FOR EACH ROW EXECUTE FUNCTION immutable_duel_reward_event();

-- Deferred so a valid transaction may insert a duel and its evidence together.
-- Both old INSERT-already-rated and UPDATE-to-rated writers fail closed.
-- Take the write fence before installing the guards and cohort upper bound.
LOCK TABLE duels IN ACCESS EXCLUSIVE MODE;
CREATE FUNCTION require_duel_reward_events() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    policy duel_reward_policy;
BEGIN
    IF NEW.rating_status <> 'rated' THEN RETURN NEW; END IF;
    IF TG_OP = 'UPDATE' AND OLD.rating_status = 'rated'
       AND OLD.settled_at IS NOT DISTINCT FROM NEW.settled_at THEN RETURN NEW; END IF;
    SELECT * INTO policy FROM duel_reward_policy WHERE singleton;
    IF NOT FOUND OR policy.rule_version <> 1 THEN
        RAISE EXCEPTION 'The duel reward policy is unavailable'
            USING ERRCODE='23514', CONSTRAINT='duel_reward_policy_required';
    END IF;
    IF NEW.status <> 'finished' OR NEW.settled_at IS NULL
       OR NEW.settled_at < policy.activated_at
       OR (SELECT count(*) FROM duel_players WHERE duel_id=NEW.id) <> 2
       OR NOT EXISTS (SELECT 1 FROM duel_players WHERE duel_id=NEW.id AND NOT is_ghost)
       OR EXISTS (
           SELECT 1 FROM duel_players p
           LEFT JOIN duel_reward_events e ON e.duel_id=p.duel_id AND e.user_id=p.user_id
           WHERE p.duel_id=NEW.id AND NOT p.is_ghost AND
             (e.duel_id IS NULL OR e.rule_version<>policy.rule_version
              OR e.settled_at<>NEW.settled_at OR e.ghost_match<>NEW.is_ghost)
       ) OR EXISTS (
           SELECT 1 FROM duel_players p JOIN duel_reward_events e
             ON e.duel_id=p.duel_id AND e.user_id=p.user_id
           WHERE p.duel_id=NEW.id AND p.is_ghost
       ) THEN
        RAISE EXCEPTION 'A rated duel requires its reward decision'
            USING ERRCODE='23514', CONSTRAINT='duel_reward_events_required';
    END IF;
    RETURN NEW;
END
$$;
CREATE CONSTRAINT TRIGGER duel_reward_events_required
AFTER INSERT OR UPDATE ON duels DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION require_duel_reward_events();

-- This is the first trusted instant after the write fence and guards exist.
INSERT INTO duel_reward_policy(singleton,rule_version,activated_at)
VALUES(true,1,clock_timestamp());
