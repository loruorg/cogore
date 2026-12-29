-- A week keeps one immutable selection before its one possible SMTP start.
-- Existing rows have no trusted selection. They remain readable but cannot
-- start through the new guards. No old migration or ledger row is rewritten.
ALTER TABLE friend_digest_attempts
    ADD COLUMN selection_sealed_at timestamptz,
    ADD COLUMN authority_hash bytea,
    ADD CONSTRAINT friend_digest_authority CHECK(authority_hash IS NULL OR octet_length(authority_hash)=32),
    ADD CONSTRAINT friend_digest_seal_time CHECK(selection_sealed_at IS NULL OR
        (isfinite(selection_sealed_at) AND authority_hash IS NOT NULL
         AND selection_sealed_at>=prepared_at
         AND (started_at IS NULL OR started_at>=selection_sealed_at)));

CREATE TABLE friend_digest_selection (
    user_id uuid NOT NULL,
    week_start date NOT NULL,
    slot smallint NOT NULL CHECK(slot BETWEEN 0 AND 2),
    bucket date NOT NULL CHECK(isfinite(bucket)),
    generation bigint NOT NULL CHECK(generation>=0),
    purpose text NOT NULL DEFAULT 'friendDigest' CHECK(purpose='friendDigest'),
    source_slot smallint NOT NULL CHECK(source_slot BETWEEN 0 AND 2),
    peer_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    visibility_epoch bigint NOT NULL CHECK(visibility_epoch>=0),
    incarnation bigint NOT NULL CHECK(incarnation>0),
    level_ref text NOT NULL CHECK(octet_length(level_ref) BETWEEN 1 AND 512),
    sim_version text NOT NULL CHECK(octet_length(sim_version) BETWEEN 1 AND 128),
    content_version text NOT NULL CHECK(octet_length(content_version) BETWEEN 1 AND 128),
    seed text NOT NULL CHECK(seed ~ '^(0|[1-9][0-9]{0,19})$'
        AND seed::numeric<=18446744073709551615),
    source_run_id uuid NOT NULL REFERENCES notice_record_sources(source_run_id) ON DELETE CASCADE,
    source_revision bigint NOT NULL CHECK(source_revision>0),
    source_at timestamptz NOT NULL CHECK(isfinite(source_at)),
    metrics smallint NOT NULL CHECK(metrics BETWEEN 1 AND 7),
    source_cost notice_metric, source_p99 notice_metric, source_parts notice_part_count,
    old_cost notice_metric, old_p99 notice_metric, old_parts notice_part_count,
    target_cost notice_metric, target_p99 notice_metric, target_parts notice_part_count,
    old_cost_run uuid REFERENCES runs(id) ON DELETE CASCADE,
    old_p99_run uuid REFERENCES runs(id) ON DELETE CASCADE,
    old_parts_run uuid REFERENCES runs(id) ON DELETE CASCADE,
    target_cost_run uuid REFERENCES runs(id) ON DELETE CASCADE,
    target_p99_run uuid REFERENCES runs(id) ON DELETE CASCADE,
    target_parts_run uuid REFERENCES runs(id) ON DELETE CASCADE,
    CHECK(bucket>=week_start AND bucket<week_start+7),
    CHECK((old_cost IS NULL)=(old_cost_run IS NULL)),
    CHECK((old_p99 IS NULL)=(old_p99_run IS NULL)),
    CHECK((old_parts IS NULL)=(old_parts_run IS NULL)),
    CHECK((target_cost IS NULL)=(target_cost_run IS NULL)),
    CHECK((target_p99 IS NULL)=(target_p99_run IS NULL)),
    CHECK((target_parts IS NULL)=(target_parts_run IS NULL)),
    CHECK((metrics & 1)=0 OR (source_cost IS NOT NULL AND old_cost IS NOT NULL
        AND target_cost IS NOT NULL AND source_cost<old_cost
        AND source_cost<target_cost AND old_cost>=target_cost)),
    CHECK((metrics & 2)=0 OR (source_p99 IS NOT NULL AND old_p99 IS NOT NULL
        AND target_p99 IS NOT NULL AND source_p99<old_p99
        AND source_p99<target_p99 AND old_p99>=target_p99)),
    CHECK((metrics & 4)=0 OR (source_parts IS NOT NULL AND old_parts IS NOT NULL
        AND target_parts IS NOT NULL AND source_parts<old_parts
        AND source_parts<target_parts AND old_parts>=target_parts)),
    PRIMARY KEY(user_id,week_start,slot),
    UNIQUE(user_id,week_start,peer_id,level_ref),
    FOREIGN KEY(user_id,week_start) REFERENCES friend_digest_attempts ON DELETE CASCADE,
    FOREIGN KEY(user_id,purpose,bucket,peer_id,level_ref)
        REFERENCES notice_record_refs(user_id,purpose,bucket,peer_id,level_ref) ON DELETE CASCADE
);
CREATE INDEX friend_digest_selection_peer ON friend_digest_selection(peer_id);
CREATE INDEX friend_digest_selection_source ON friend_digest_selection(source_run_id);
CREATE INDEX friend_digest_selection_old_cost ON friend_digest_selection(old_cost_run) WHERE old_cost_run IS NOT NULL;
CREATE INDEX friend_digest_selection_old_p99 ON friend_digest_selection(old_p99_run) WHERE old_p99_run IS NOT NULL;
CREATE INDEX friend_digest_selection_old_parts ON friend_digest_selection(old_parts_run) WHERE old_parts_run IS NOT NULL;
CREATE INDEX friend_digest_selection_target_cost ON friend_digest_selection(target_cost_run) WHERE target_cost_run IS NOT NULL;
CREATE INDEX friend_digest_selection_target_p99 ON friend_digest_selection(target_p99_run) WHERE target_p99_run IS NOT NULL;
CREATE INDEX friend_digest_selection_target_parts ON friend_digest_selection(target_parts_run) WHERE target_parts_run IS NOT NULL;

CREATE FUNCTION friend_digest_selection_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE attempt friend_digest_attempts; daily notice_record_refs; daily_generation bigint; daily_state text;
BEGIN
    PERFORM notice_before_write();
    IF TG_OP='UPDATE' THEN RAISE EXCEPTION 'digest selection is immutable'; END IF;
    SELECT * INTO attempt FROM friend_digest_attempts
        WHERE user_id=NEW.user_id AND week_start=NEW.week_start FOR UPDATE;
    IF NOT FOUND OR attempt.state<>'pending' OR attempt.selection_sealed_at IS NOT NULL
       OR attempt.authority_hash IS NULL OR attempt.generation<>NEW.generation THEN
        RAISE EXCEPTION 'digest selection is closed';
    END IF;
    SELECT * INTO daily FROM notice_record_refs
        WHERE user_id=NEW.user_id AND purpose='friendDigest'
          AND bucket=NEW.bucket AND slot=NEW.source_slot;
    IF NOT FOUND THEN RAISE EXCEPTION 'digest daily evidence is missing'; END IF;
    SELECT generation,state INTO daily_generation,daily_state FROM notice_record_batches
        WHERE user_id=NEW.user_id AND purpose='friendDigest' AND bucket=NEW.bucket;
    IF NOT FOUND OR daily_state<>'sealed' OR daily_generation<>NEW.generation
       OR (to_jsonb(NEW)-ARRAY['week_start','generation','source_slot','slot'])
          IS DISTINCT FROM (to_jsonb(daily)-'slot') THEN
        RAISE EXCEPTION 'digest daily evidence changed';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER friend_digest_selection_guard BEFORE INSERT OR UPDATE ON friend_digest_selection
FOR EACH ROW EXECUTE FUNCTION friend_digest_selection_guard();
-- The existing guard also verifies every source and previous/target history
-- point. Its common column names have the same meaning in this typed copy.
CREATE TRIGGER friend_digest_selection_evidence BEFORE INSERT ON friend_digest_selection
FOR EACH ROW EXECUTE FUNCTION notice_reference_owners();

CREATE FUNCTION friend_digest_attempt_guard() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE members integer;
BEGIN
    PERFORM notice_before_write();
    IF TG_OP='INSERT' THEN
        IF NEW.state<>'pending' OR NEW.authority_hash IS NULL
            OR NEW.selection_sealed_at IS NOT NULL OR NEW.started_at IS NOT NULL
            OR NEW.completed_at IS NOT NULL THEN
            RAISE EXCEPTION 'digest attempt must start pending';
        END IF;
        RETURN NEW;
    END IF;
    IF ROW(NEW.user_id,NEW.week_start,NEW.generation,NEW.prepared_at,NEW.authority_hash)
       IS DISTINCT FROM ROW(OLD.user_id,OLD.week_start,OLD.generation,OLD.prepared_at,OLD.authority_hash)
       OR (OLD.selection_sealed_at IS NOT NULL AND NEW.selection_sealed_at IS DISTINCT FROM OLD.selection_sealed_at)
       OR (OLD.started_at IS NOT NULL AND NEW.started_at IS DISTINCT FROM OLD.started_at) THEN
        RAISE EXCEPTION 'digest attempt identity is immutable';
    END IF;
    IF OLD.state IN ('complete','skipped','uncertain') THEN
        IF NEW IS DISTINCT FROM OLD THEN RAISE EXCEPTION 'digest attempt is terminal'; END IF;
        RETURN NEW;
    END IF;
    IF (OLD.state='pending' AND NEW.state NOT IN ('pending','started','skipped'))
       OR (OLD.state='started' AND NEW.state NOT IN ('complete','skipped','uncertain')) THEN
        RAISE EXCEPTION 'invalid digest transition';
    END IF;
    IF OLD.selection_sealed_at IS NULL AND NEW.selection_sealed_at IS NOT NULL THEN
        SELECT count(*) INTO members FROM friend_digest_selection
            WHERE user_id=NEW.user_id AND week_start=NEW.week_start;
        IF OLD.state<>'pending' OR NEW.state NOT IN ('pending','skipped')
            OR (members=0 AND NEW.state<>'skipped') OR (members>0 AND NEW.state<>'pending') THEN
            RAISE EXCEPTION 'invalid digest seal';
        END IF;
    END IF;
    IF NEW.state='started' THEN
        IF OLD.selection_sealed_at IS NULL OR NEW.started_at IS NULL
           OR NOT EXISTS(SELECT 1 FROM friend_digest_selection WHERE user_id=NEW.user_id AND week_start=NEW.week_start)
           OR (NEW.started_at AT TIME ZONE 'UTC')::date<>NEW.week_start+7
           OR (NEW.started_at AT TIME ZONE 'UTC')::time<TIME '09:00'
           OR (NEW.started_at AT TIME ZONE 'UTC')::time>=TIME '10:00' THEN
            RAISE EXCEPTION 'digest start is outside its sealed slot';
        END IF;
    ELSIF OLD.started_at IS NULL AND NEW.started_at IS NOT NULL THEN
        RAISE EXCEPTION 'digest start requires started state';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER friend_digest_attempt_guard BEFORE INSERT OR UPDATE ON friend_digest_attempts
FOR EACH ROW EXECUTE FUNCTION friend_digest_attempt_guard();

-- A caller cannot commit an incomplete copy before the weekly seal. This
-- deferred check also permits an empty skipped week without a child row.
CREATE FUNCTION friend_digest_selection_commit_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM friend_digest_selection s JOIN friend_digest_attempts a
        USING(user_id,week_start) WHERE s.user_id=NEW.user_id AND s.week_start=NEW.week_start
        AND a.selection_sealed_at IS NULL) THEN
        RAISE EXCEPTION 'digest membership must commit with its seal';
    END IF;
    RETURN NEW;
END;
$$;
CREATE CONSTRAINT TRIGGER friend_digest_selection_commit_guard
AFTER INSERT ON friend_digest_selection DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION friend_digest_selection_commit_guard();
