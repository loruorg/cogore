-- Private, versioned challenge attempts. Campaign authorities remain separate.
ALTER TABLE runs DROP CONSTRAINT runs_mode_check;
ALTER TABLE runs ADD CONSTRAINT runs_mode_check
    CHECK (mode IN ('practice','ranked','daily','duel','challenge'));
ALTER TABLE runs ADD CONSTRAINT runs_challenge_identity CHECK (
    (mode='challenge')=(left(level_ref,10)='challenge:')
    AND (mode<>'challenge' OR (
        level_ref ~ '^challenge:[a-z0-9][a-z0-9-]{0,63}:[a-z0-9][a-z0-9-]{0,63}$'
        AND duel_id IS NULL AND content_version IS NOT NULL))
);

DO $$
DECLARE found_name text;
BEGIN
    SELECT conname INTO STRICT found_name FROM pg_constraint
    WHERE conrelid='notice_run_history'::regclass AND contype='c'
      AND pg_get_constraintdef(oid) LIKE '%(projection).mode%';
    EXECUTE format('ALTER TABLE notice_run_history DROP CONSTRAINT %I',found_name);
END;
$$;
ALTER TABLE notice_run_history ADD CONSTRAINT notice_run_history_mode_check
    CHECK ((projection).mode IN ('practice','ranked','daily','duel','challenge')
        AND (projection).mode IS NOT NULL);

-- Keep the original activity rule byte-for-byte except this explicit exclusion.
CREATE OR REPLACE FUNCTION notice_activity_time(r runs) RETURNS timestamptz
LANGUAGE plpgsql STABLE AS $$
DECLARE d duels; p duel_players;
BEGIN
    IF r.mode='challenge' OR left(r.level_ref,10)='challenge:' THEN RETURN NULL; END IF;
    IF r.user_id IS NULL OR NOT r.verified OR jsonb_typeof(r.report)<>'object'
       OR jsonb_typeof(r.report->'pass') IS DISTINCT FROM 'boolean' THEN
        RETURN NULL;
    END IF;
    IF r.duel_id IS NULL THEN
        IF r.mode='duel' THEN RETURN NULL; END IF;
        IF NOT isfinite(r.created_at) THEN
            RAISE EXCEPTION 'notice activity time is not finite';
        END IF;
        RETURN r.created_at;
    END IF;
    SELECT * INTO d FROM duels WHERE id=r.duel_id;
    SELECT * INTO p FROM duel_players WHERE duel_id=r.duel_id AND user_id=r.user_id;
    IF p.user_id IS NULL OR p.is_ghost OR d.started_at IS NULL OR d.ends_at IS NULL
       OR NOT isfinite(d.started_at) OR NOT isfinite(d.ends_at)
       OR d.started_at>d.ends_at THEN RETURN NULL; END IF;
    IF p.run_id=r.id THEN RETURN d.ends_at; END IF;
    IF NOT isfinite(r.created_at) THEN
        RAISE EXCEPTION 'notice activity time is not finite';
    END IF;
    IF r.created_at BETWEEN d.started_at AND d.ends_at THEN RETURN r.created_at; END IF;
    RETURN NULL;
END;
$$;

CREATE TABLE challenge_attempts (
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    id uuid NOT NULL,
    challenge_id text NOT NULL CHECK(challenge_id ~ '^[a-z0-9][a-z0-9-]{0,63}$'),
    content_version text NOT NULL CHECK(octet_length(content_version) BETWEEN 1 AND 128),
    sim_version text NOT NULL CHECK(octet_length(sim_version) BETWEEN 1 AND 128),
    source_hash bytea NOT NULL CHECK(octet_length(source_hash)=32),
    burn_seed text NOT NULL CHECK(burn_seed ~ '^(0|[1-9][0-9]{0,19})$'),
    stage_count smallint NOT NULL CHECK(stage_count BETWEEN 4 AND 6),
    next_stage smallint NOT NULL DEFAULT 0 CHECK(next_stage BETWEEN 0 AND stage_count),
    state text NOT NULL DEFAULT 'open' CHECK(state IN ('open','finished')),
    created_at timestamptz NOT NULL CHECK(isfinite(created_at)),
    updated_at timestamptz NOT NULL CHECK(isfinite(updated_at) AND updated_at>=created_at),
    PRIMARY KEY(user_id,id),
    CHECK(state='open' OR next_stage=stage_count)
);
CREATE INDEX challenge_attempts_latest ON challenge_attempts
    (user_id,challenge_id,content_version,sim_version,created_at DESC,id DESC);

-- A failed stage still needs its exact private replay identity.
ALTER TABLE runs ADD COLUMN challenge_attempt_id uuid;
ALTER TABLE runs ADD COLUMN challenge_input_hash bytea;
ALTER TABLE runs ADD COLUMN challenge_source_hash bytea;
ALTER TABLE runs ADD CONSTRAINT runs_challenge_evidence CHECK (
    (mode='challenge' AND challenge_attempt_id IS NOT NULL
        AND challenge_input_hash IS NOT NULL AND octet_length(challenge_input_hash)=32
        AND challenge_source_hash IS NOT NULL AND octet_length(challenge_source_hash)=32)
    OR (mode<>'challenge' AND challenge_attempt_id IS NULL
        AND challenge_input_hash IS NULL AND challenge_source_hash IS NULL)
);
ALTER TABLE runs ADD CONSTRAINT runs_challenge_attempt
    FOREIGN KEY(user_id,challenge_attempt_id) REFERENCES challenge_attempts(user_id,id)
    DEFERRABLE INITIALLY DEFERRED;

CREATE TABLE challenge_stage_results (
    user_id uuid NOT NULL,
    attempt_id uuid NOT NULL,
    ordinal smallint NOT NULL CHECK(ordinal BETWEEN 1 AND 6),
    stage_id text NOT NULL CHECK(stage_id ~ '^[a-z0-9][a-z0-9-]{0,63}$' AND stage_id<>'burn-in'),
    run_id uuid NOT NULL UNIQUE REFERENCES runs(id),
    input_hash bytea NOT NULL CHECK(octet_length(input_hash)=32),
    submission_hash bytea NOT NULL CHECK(octet_length(submission_hash)=32),
    PRIMARY KEY(user_id,attempt_id,ordinal),
    UNIQUE(user_id,attempt_id,stage_id),
    FOREIGN KEY(user_id,attempt_id) REFERENCES challenge_attempts(user_id,id) ON DELETE CASCADE
);
CREATE TABLE challenge_final_results (
    user_id uuid NOT NULL,
    attempt_id uuid NOT NULL,
    run_id uuid NOT NULL UNIQUE REFERENCES runs(id),
    final_stage_run_id uuid NOT NULL REFERENCES runs(id),
    board_hash text NOT NULL CHECK(board_hash ~ '^[0-9a-f]{64}$'),
    input_hash bytea NOT NULL CHECK(octet_length(input_hash)=32),
    submission_hash bytea NOT NULL CHECK(octet_length(submission_hash)=32),
    completed_at timestamptz NOT NULL CHECK(isfinite(completed_at)),
    PRIMARY KEY(user_id,attempt_id),
    FOREIGN KEY(user_id,attempt_id) REFERENCES challenge_attempts(user_id,id) ON DELETE CASCADE
);

CREATE FUNCTION challenge_immutable_result() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP='UPDATE' THEN RAISE EXCEPTION 'challenge results are immutable'; END IF;
    IF EXISTS(SELECT 1 FROM users WHERE id=OLD.user_id) THEN
        RAISE EXCEPTION 'challenge results remain with their owner';
    END IF;
    RETURN OLD;
END;
$$;
CREATE TRIGGER challenge_stage_results_immutable BEFORE UPDATE OR DELETE ON challenge_stage_results
    FOR EACH ROW EXECUTE FUNCTION challenge_immutable_result();
CREATE TRIGGER challenge_final_results_immutable BEFORE UPDATE OR DELETE ON challenge_final_results
    FOR EACH ROW EXECUTE FUNCTION challenge_immutable_result();

CREATE FUNCTION challenge_result_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE a challenge_attempts; r runs; last_run runs;
BEGIN
    SELECT * INTO STRICT a FROM challenge_attempts
        WHERE user_id=NEW.user_id AND id=NEW.attempt_id FOR UPDATE;
    SELECT * INTO STRICT r FROM runs WHERE id=NEW.run_id;
    IF a.state<>'open' OR r.user_id IS DISTINCT FROM a.user_id OR r.mode<>'challenge'
       OR NOT r.verified OR r.content_version IS DISTINCT FROM a.content_version
       OR r.sim_version IS DISTINCT FROM a.sim_version
       OR r.challenge_attempt_id IS DISTINCT FROM a.id
       OR r.challenge_source_hash IS DISTINCT FROM a.source_hash
       OR NEW.input_hash IS DISTINCT FROM r.challenge_input_hash THEN
        RAISE EXCEPTION 'challenge result identity is invalid';
    END IF;
    IF TG_TABLE_NAME='challenge_stage_results' THEN
        IF NEW.ordinal<>a.next_stage+1 OR NEW.ordinal>a.stage_count
           OR r.level_ref IS DISTINCT FROM 'challenge:'||a.challenge_id||':'||NEW.stage_id
           OR r.report->>'pass' IS DISTINCT FROM 'true' THEN
            RAISE EXCEPTION 'challenge stage order is invalid';
        END IF;
    ELSE
        SELECT r0.* INTO STRICT last_run FROM challenge_stage_results s
            JOIN runs r0 ON r0.id=s.run_id
            WHERE s.user_id=a.user_id AND s.attempt_id=a.id AND s.ordinal=a.stage_count;
        IF a.next_stage<>a.stage_count
           OR r.level_ref IS DISTINCT FROM 'challenge:'||a.challenge_id||':burn-in'
           OR r.seed IS DISTINCT FROM a.burn_seed OR r.hint_tier<>0
           OR NEW.final_stage_run_id IS DISTINCT FROM last_run.id
           OR r.board_hash IS DISTINCT FROM last_run.board_hash
           OR NEW.board_hash IS DISTINCT FROM last_run.board_hash
           OR r.board IS DISTINCT FROM last_run.board THEN
            RAISE EXCEPTION 'challenge final board is invalid';
        END IF;
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER challenge_stage_identity BEFORE INSERT ON challenge_stage_results
    FOR EACH ROW EXECUTE FUNCTION challenge_result_guard();
CREATE TRIGGER challenge_final_identity BEFORE INSERT ON challenge_final_results
    FOR EACH ROW EXECUTE FUNCTION challenge_result_guard();

CREATE FUNCTION challenge_attempt_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP='INSERT' THEN
        IF NEW.next_stage<>0 OR NEW.state<>'open' THEN
            RAISE EXCEPTION 'challenge attempts start with no result';
        END IF;
        RETURN NEW;
    END IF;
    IF TG_OP='DELETE' THEN
        IF EXISTS(SELECT 1 FROM users WHERE id=OLD.user_id) THEN
            RAISE EXCEPTION 'challenge attempts remain with their owner';
        END IF;
        RETURN OLD;
    END IF;
    IF ROW(NEW.user_id,NEW.id,NEW.challenge_id,NEW.content_version,NEW.sim_version,
           NEW.source_hash,NEW.burn_seed,NEW.stage_count,NEW.created_at)
       IS DISTINCT FROM ROW(OLD.user_id,OLD.id,OLD.challenge_id,OLD.content_version,OLD.sim_version,
           OLD.source_hash,OLD.burn_seed,OLD.stage_count,OLD.created_at)
       OR OLD.state='finished' OR NEW.updated_at<OLD.updated_at THEN
        RAISE EXCEPTION 'challenge attempt identity is immutable';
    END IF;
    IF NEW.next_stage<>OLD.next_stage THEN
        IF NEW.next_stage<>OLD.next_stage+1 OR NOT EXISTS(SELECT 1 FROM challenge_stage_results
            WHERE user_id=NEW.user_id AND attempt_id=NEW.id AND ordinal=NEW.next_stage) THEN
            RAISE EXCEPTION 'challenge advancement needs its exact result';
        END IF;
    END IF;
    IF NEW.state='finished' AND NOT EXISTS(SELECT 1 FROM challenge_final_results
        WHERE user_id=NEW.user_id AND attempt_id=NEW.id) THEN
        RAISE EXCEPTION 'challenge completion needs its exact result';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER challenge_attempt_identity BEFORE INSERT OR UPDATE OR DELETE ON challenge_attempts
    FOR EACH ROW EXECUTE FUNCTION challenge_attempt_guard();

CREATE FUNCTION challenge_run_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP='INSERT' THEN
        IF NEW.mode='challenge' AND NEW.user_id IS NULL THEN
            RAISE EXCEPTION 'challenge submission needs an owner';
        END IF;
    ELSIF OLD.mode='challenge' OR NEW.mode='challenge' THEN
        -- The existing account-deletion guard alone can authorize owner removal.
        IF (to_jsonb(NEW)-'user_id') IS DISTINCT FROM (to_jsonb(OLD)-'user_id')
           OR (NEW.user_id IS DISTINCT FROM OLD.user_id AND NEW.user_id IS NOT NULL) THEN
            RAISE EXCEPTION 'challenge run evidence is immutable';
        END IF;
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER challenge_run_evidence BEFORE INSERT OR UPDATE ON runs
    FOR EACH ROW EXECUTE FUNCTION challenge_run_guard();

-- A forged campaign claim is never challenge authority, even for an old writer.
ALTER TABLE progress ADD CONSTRAINT progress_campaign_identity
    CHECK(left(level_ref,10)<>'challenge:') NOT VALID;
ALTER TABLE verified_level_bests ADD CONSTRAINT verified_level_bests_campaign_identity
    CHECK(left(level_ref,10)<>'challenge:') NOT VALID;
