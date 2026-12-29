-- RET-05b. New private notice state. Existing rewards, consent and source data stay intact.
-- Development checkpoint: history/friend delivery guards are added in this same new migration
-- before its complete isolated migration proof. Never apply this file to the shared DB020.
ALTER TABLE retention_notice_state
    ADD COLUMN last_verified_run_at timestamptz CHECK (isfinite(last_verified_run_at)),
    ADD COLUMN last_verified_run_id uuid REFERENCES runs(id) ON DELETE SET NULL,
    ADD COLUMN idle_paused_at timestamptz CHECK (isfinite(idle_paused_at)),
    ADD COLUMN idle_anchor_at timestamptz CHECK (isfinite(idle_anchor_at)),
    ADD COLUMN idle_epoch bigint NOT NULL DEFAULT 0 CHECK (idle_epoch >= 0),
    ADD COLUMN pause_notice_epoch bigint NOT NULL DEFAULT 0 CHECK (pause_notice_epoch >= 0),
    ADD COLUMN peer_visibility_epoch bigint NOT NULL DEFAULT 0 CHECK (peer_visibility_epoch >= 0),
    ADD CONSTRAINT retention_idle_pair CHECK ((idle_paused_at IS NULL) = (idle_anchor_at IS NULL)),
    ADD CONSTRAINT retention_pause_epoch CHECK (pause_notice_epoch <= idle_epoch);

CREATE TABLE retention_notices (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind text NOT NULL CHECK (kind IN ('reminderPaused','friendRecordBeaten')),
    bucket date NOT NULL CHECK (isfinite(bucket)),
    consent_generation bigint NOT NULL CHECK (consent_generation >= 0),
    idle_epoch bigint CHECK (idle_epoch > 0),
    created_at timestamptz NOT NULL CHECK (isfinite(created_at)),
    read_at timestamptz CHECK (isfinite(read_at) AND read_at >= created_at),
    CHECK ((kind='reminderPaused') = (idle_epoch IS NOT NULL)),
    UNIQUE(user_id,kind,bucket),
    UNIQUE(user_id,idle_epoch)
);
CREATE INDEX retention_notices_owner_page ON retention_notices(user_id,created_at DESC,id DESC);

-- One rule serves the native write hook and the fallback query. JSON null is absent,
-- not a verified failed play. A final judged row uses live ends_at, not judge time.
CREATE FUNCTION notice_activity_time(r runs) RETURNS timestamptz
LANGUAGE plpgsql STABLE AS $$
DECLARE d duels; p duel_players;
BEGIN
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

LOCK TABLE users, runs, run_evaluations, friends IN SHARE ROW EXCLUSIVE MODE;

CREATE DOMAIN notice_metric AS double precision
    CHECK (VALUE >= 0 AND VALUE < 'Infinity'::double precision);
CREATE DOMAIN notice_part_count AS bigint CHECK (VALUE BETWEEN 0 AND 4294967295);
CREATE TYPE notice_run_projection AS (
    level_ref text, mode text, seed text, sim_version text, content_version text,
    verified boolean, report_state text, passed boolean,
    cost notice_metric, p99 notice_metric, parts notice_part_count,
    created_at timestamptz, played_at timestamptz
);
CREATE TYPE notice_evaluation_projection AS (
    status text, cost notice_metric, p99 notice_metric, parts notice_part_count,
    evaluated_at timestamptz
);

-- Read only numeric JSON fields. Missing and JSON-null fields remain absent.
-- A bad present value rejects the transaction, rather than becoming zero.
CREATE FUNCTION notice_metric_value(body jsonb, name text) RETURNS notice_metric
LANGUAGE plpgsql IMMUTABLE AS $$
BEGIN
    IF body IS NULL OR body->name IS NULL OR body->name='null'::jsonb THEN RETURN NULL; END IF;
    IF jsonb_typeof(body->name)<>'number' THEN RAISE EXCEPTION 'invalid notice metric'; END IF;
    RETURN (body->>name)::notice_metric;
END;
$$;
CREATE FUNCTION notice_parts_value(body jsonb) RETURNS notice_part_count
LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE n numeric;
BEGIN
    IF body IS NULL OR body->'parts' IS NULL OR body->'parts'='null'::jsonb THEN RETURN NULL; END IF;
    IF jsonb_typeof(body->'parts')<>'number' THEN RAISE EXCEPTION 'invalid notice parts'; END IF;
    n := (body->>'parts')::numeric;
    IF trunc(n)<>n OR n<0 OR n>4294967295 THEN RAISE EXCEPTION 'invalid notice parts'; END IF;
    RETURN n::notice_part_count;
END;
$$;
CREATE FUNCTION notice_project_run(r runs, removed boolean DEFAULT false)
RETURNS notice_run_projection LANGUAGE plpgsql STABLE AS $$
DECLARE p notice_run_projection;
BEGIN
    IF octet_length(r.level_ref)>512 OR octet_length(r.sim_version)>128
       OR octet_length(r.content_version)>128 OR NOT isfinite(r.created_at) THEN
        RAISE EXCEPTION 'invalid notice run identity';
    END IF;
    p.level_ref:=r.level_ref; p.mode:=r.mode; p.seed:=r.seed;
    p.sim_version:=r.sim_version; p.content_version:=r.content_version;
    p.verified:=r.verified; p.created_at:=r.created_at;
    p.report_state:=CASE WHEN removed THEN 'deleted'
        WHEN r.report='null'::jsonb THEN 'absent' ELSE 'present' END;
    IF p.report_state='present' THEN
        IF jsonb_typeof(r.report)<>'object' THEN RAISE EXCEPTION 'invalid notice report'; END IF;
        IF r.report->'pass' IS NOT NULL AND r.report->'pass'<>'null'::jsonb THEN
            IF jsonb_typeof(r.report->'pass')<>'boolean' THEN RAISE EXCEPTION 'invalid notice pass'; END IF;
            p.passed:=(r.report->>'pass')::boolean;
        END IF;
        p.cost:=notice_metric_value(r.report,'costUsdMonth');
        p.p99:=notice_metric_value(r.report,'p99Ms'); p.parts:=notice_parts_value(r.report);
        p.played_at:=notice_activity_time(r);
    END IF;
    RETURN p;
END;
$$;
CREATE FUNCTION notice_project_evaluation(e run_evaluations, removed boolean DEFAULT false)
RETURNS notice_evaluation_projection LANGUAGE plpgsql IMMUTABLE AS $$
DECLARE p notice_evaluation_projection;
BEGIN
    IF NOT isfinite(e.evaluated_at) THEN RAISE EXCEPTION 'invalid notice evaluation time'; END IF;
    p.status:=CASE WHEN removed THEN 'deleted' ELSE e.status END;
    p.evaluated_at:=e.evaluated_at;
    IF p.status IN ('pass','fail') THEN
        p.cost:=notice_metric_value(e.report,'costUsdMonth');
        p.p99:=notice_metric_value(e.report,'p99Ms'); p.parts:=notice_parts_value(e.report);
    END IF;
    RETURN p;
END;
$$;

CREATE TABLE notice_acceptance_clock (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    revision bigint NOT NULL CHECK (revision>=0),
    last_transaction xid8
);
INSERT INTO notice_acceptance_clock(singleton,revision) VALUES(true,0);

-- No run FK: an ordinary run deletion must leave its tombstone at old boundaries.
CREATE TABLE notice_run_origins (
    run_id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    baseline boolean NOT NULL,
    created_transaction xid8 NOT NULL,
    final_transaction xid8,
    final_revision bigint CHECK (final_revision>0)
);
CREATE INDEX notice_run_origins_owner ON notice_run_origins(user_id,run_id);
CREATE INDEX runs_notice_history_owner ON runs(user_id,id) WHERE user_id IS NOT NULL;
CREATE TABLE notice_run_history (
    run_id uuid NOT NULL, revision bigint NOT NULL CHECK (revision>=0),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    projection notice_run_projection NOT NULL,
    CHECK ((projection).level_ref IS NOT NULL AND octet_length((projection).level_ref) BETWEEN 1 AND 512),
    CHECK ((projection).mode IN ('practice','ranked','daily','duel') AND (projection).mode IS NOT NULL),
    CHECK ((projection).seed IS NOT NULL AND (projection).seed ~ '^(0|[1-9][0-9]{0,19})$'),
    CHECK ((projection).sim_version IS NOT NULL AND octet_length((projection).sim_version) BETWEEN 1 AND 128),
    CHECK ((projection).content_version IS NULL OR octet_length((projection).content_version) BETWEEN 1 AND 128),
    CHECK ((projection).verified IS NOT NULL AND (projection).report_state IN ('absent','present','deleted')),
    CHECK ((projection).created_at IS NOT NULL AND isfinite((projection).created_at)),
    CHECK ((projection).played_at IS NULL OR isfinite((projection).played_at)),
    CHECK ((projection).report_state='present' OR ((projection).passed IS NULL AND (projection).cost IS NULL
        AND (projection).p99 IS NULL AND (projection).parts IS NULL AND (projection).played_at IS NULL)),
    PRIMARY KEY(run_id,revision)
);
CREATE INDEX notice_run_history_owner ON notice_run_history(user_id,run_id,revision DESC);
CREATE TABLE notice_run_pending (
    transaction_id xid8 NOT NULL, run_id uuid NOT NULL,
    user_id uuid NOT NULL,
    projection notice_run_projection NOT NULL,
    PRIMARY KEY(transaction_id,run_id)
);

CREATE TABLE notice_evaluation_origins (
    run_id uuid NOT NULL, sim_version text NOT NULL, content_version text NOT NULL,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    baseline boolean NOT NULL, created_transaction xid8 NOT NULL,
    final_transaction xid8, final_revision bigint CHECK (final_revision>0),
    PRIMARY KEY(run_id,sim_version,content_version)
);
CREATE TABLE notice_evaluation_history (
    run_id uuid NOT NULL, sim_version text NOT NULL, content_version text NOT NULL,
    revision bigint NOT NULL CHECK (revision>=0),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    projection notice_evaluation_projection NOT NULL,
    CHECK ((projection).status IS NOT NULL AND (projection).status IN ('pass','fail','invalid','deleted')),
    CHECK ((projection).evaluated_at IS NOT NULL AND isfinite((projection).evaluated_at)),
    CHECK ((projection).status IN ('pass','fail') OR ((projection).cost IS NULL AND (projection).p99 IS NULL AND (projection).parts IS NULL)),
    PRIMARY KEY(run_id,sim_version,content_version,revision)
);
CREATE INDEX notice_evaluation_history_owner ON notice_evaluation_history(user_id,run_id);
CREATE TABLE notice_evaluation_pending (
    transaction_id xid8 NOT NULL, run_id uuid NOT NULL,
    sim_version text NOT NULL, content_version text NOT NULL,
    user_id uuid NOT NULL, projection notice_evaluation_projection NOT NULL,
    PRIMARY KEY(transaction_id,run_id,sim_version,content_version)
);

CREATE FUNCTION notice_before_write() RETURNS void LANGUAGE plpgsql AS $$
DECLARE last xid8;
BEGIN
    SELECT last_transaction INTO last FROM notice_acceptance_clock WHERE singleton;
    IF NOT FOUND THEN RAISE EXCEPTION 'notice acceptance policy is not visible'; END IF;
    IF last=pg_current_xact_id() THEN RAISE EXCEPTION 'notice write follows final acceptance'; END IF;
END;
$$;

CREATE FUNCTION notice_track_run() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE owner uuid; key uuid; old_projection notice_run_projection; p notice_run_projection;
BEGIN
    IF TG_OP='UPDATE' AND (NEW.id IS DISTINCT FROM OLD.id) THEN
        RAISE EXCEPTION 'notice run identity is immutable';
    END IF;
    IF TG_OP='UPDATE' AND NEW.user_id IS DISTINCT FROM OLD.user_id THEN
        IF OLD.user_id IS NULL OR NEW.user_id IS NOT NULL THEN
            RAISE EXCEPTION 'notice run owner is immutable';
        END IF;
        -- The deferred guard requires an actual account deletion, not a flag.
        RETURN NEW;
    END IF;
    owner:=CASE WHEN TG_OP='DELETE' THEN OLD.user_id ELSE NEW.user_id END;
    key:=CASE WHEN TG_OP='DELETE' THEN OLD.id ELSE NEW.id END;
    IF owner IS NULL THEN RETURN COALESCE(NEW,OLD); END IF;
    p:=CASE WHEN TG_OP='DELETE' THEN notice_project_run(OLD,true) ELSE notice_project_run(NEW) END;
    IF TG_OP='UPDATE' AND p IS NOT DISTINCT FROM notice_project_run(OLD) THEN RETURN NEW; END IF;
    PERFORM notice_before_write();
    IF TG_OP='INSERT' THEN
        INSERT INTO notice_run_origins(run_id,user_id,baseline,created_transaction)
        VALUES(key,owner,false,pg_current_xact_id());
    ELSE
        old_projection:=notice_project_run(OLD);
        INSERT INTO notice_run_origins(run_id,user_id,baseline,created_transaction)
        VALUES(key,owner,true,pg_current_xact_id()) ON CONFLICT(run_id) DO NOTHING;
        IF FOUND THEN
            INSERT INTO notice_run_history(run_id,revision,user_id,projection)
            VALUES(key,0,owner,old_projection);
        END IF;
    END IF;
    INSERT INTO notice_run_pending(transaction_id,run_id,user_id,projection)
    VALUES(pg_current_xact_id(),key,owner,p)
    ON CONFLICT(transaction_id,run_id) DO UPDATE SET projection=EXCLUDED.projection;
    RETURN COALESCE(NEW,OLD);
END;
$$;
CREATE TRIGGER notice_run_insert_track AFTER INSERT ON runs
FOR EACH ROW EXECUTE FUNCTION notice_track_run();
CREATE TRIGGER notice_run_change_track BEFORE UPDATE OR DELETE ON runs
FOR EACH ROW EXECUTE FUNCTION notice_track_run();

CREATE FUNCTION notice_track_evaluation() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE owner uuid; key uuid; sv text; cv text; p notice_evaluation_projection;
BEGIN
    IF TG_OP='UPDATE' AND ROW(NEW.run_id,NEW.sim_version,NEW.content_version)
       IS DISTINCT FROM ROW(OLD.run_id,OLD.sim_version,OLD.content_version) THEN
        RAISE EXCEPTION 'notice evaluation identity is immutable';
    END IF;
    key:=CASE WHEN TG_OP='DELETE' THEN OLD.run_id ELSE NEW.run_id END;
    sv:=CASE WHEN TG_OP='DELETE' THEN OLD.sim_version ELSE NEW.sim_version END;
    cv:=CASE WHEN TG_OP='DELETE' THEN OLD.content_version ELSE NEW.content_version END;
    SELECT user_id INTO owner FROM runs WHERE id=key;
    IF owner IS NULL THEN SELECT user_id INTO owner FROM notice_run_origins WHERE run_id=key; END IF;
    IF owner IS NULL THEN RETURN COALESCE(NEW,OLD); END IF;
    p:=CASE WHEN TG_OP='DELETE' THEN notice_project_evaluation(OLD,true) ELSE notice_project_evaluation(NEW) END;
    IF TG_OP='UPDATE' AND p IS NOT DISTINCT FROM notice_project_evaluation(OLD) THEN RETURN NEW; END IF;
    PERFORM notice_before_write();
    IF TG_OP='INSERT' THEN
        INSERT INTO notice_evaluation_origins(run_id,sim_version,content_version,user_id,baseline,created_transaction)
        VALUES(key,sv,cv,owner,false,pg_current_xact_id()) ON CONFLICT DO NOTHING;
    ELSE
        INSERT INTO notice_evaluation_origins(run_id,sim_version,content_version,user_id,baseline,created_transaction)
        VALUES(key,sv,cv,owner,true,pg_current_xact_id()) ON CONFLICT DO NOTHING;
        IF FOUND THEN
            INSERT INTO notice_evaluation_history(run_id,sim_version,content_version,revision,user_id,projection)
            VALUES(key,sv,cv,0,owner,notice_project_evaluation(OLD));
        END IF;
    END IF;
    INSERT INTO notice_evaluation_pending(transaction_id,run_id,sim_version,content_version,user_id,projection)
    VALUES(pg_current_xact_id(),key,sv,cv,owner,p)
    ON CONFLICT(transaction_id,run_id,sim_version,content_version) DO UPDATE SET projection=EXCLUDED.projection;
    RETURN COALESCE(NEW,OLD);
END;
$$;
CREATE TRIGGER notice_evaluation_insert_track AFTER INSERT ON run_evaluations
FOR EACH ROW EXECUTE FUNCTION notice_track_evaluation();
CREATE TRIGGER notice_evaluation_change_track BEFORE UPDATE OR DELETE ON run_evaluations
FOR EACH ROW EXECUTE FUNCTION notice_track_evaluation();

-- The final guard compares the final source row, including absent values.
-- Intermediate writes in a transaction do not need separate acceptance times.
CREATE FUNCTION notice_guard_run() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE owner uuid; key uuid; expected notice_run_projection; saved notice_run_projection;
        current_run runs;
BEGIN
    IF TG_OP='UPDATE' AND NEW.user_id IS DISTINCT FROM OLD.user_id THEN
        IF NEW.user_id IS NOT NULL OR OLD.user_id IS NULL
           OR EXISTS(SELECT 1 FROM users WHERE id=OLD.user_id)
           OR EXISTS(SELECT 1 FROM notice_run_history WHERE user_id=OLD.user_id)
           OR EXISTS(SELECT 1 FROM notice_evaluation_history WHERE user_id=OLD.user_id) THEN
            RAISE EXCEPTION 'notice owner removal needs account deletion';
        END IF;
        RETURN NULL;
    END IF;
    owner:=CASE WHEN TG_OP='DELETE' THEN OLD.user_id ELSE NEW.user_id END;
    key:=CASE WHEN TG_OP='DELETE' THEN OLD.id ELSE NEW.id END;
    IF owner IS NULL THEN RETURN NULL; END IF;
    IF NOT EXISTS(SELECT 1 FROM users WHERE id=owner) THEN RETURN NULL; END IF;
    IF TG_OP='UPDATE' AND notice_project_run(NEW) IS NOT DISTINCT FROM notice_project_run(OLD) THEN RETURN NULL; END IF;
    SELECT * INTO current_run FROM runs WHERE id=key;
    IF TG_OP='DELETE' THEN expected:=notice_project_run(OLD,true);
    ELSIF FOUND THEN expected:=notice_project_run(current_run);
    ELSE
        SELECT (h.projection).* INTO expected FROM notice_run_history h
        JOIN notice_run_origins o USING(run_id,user_id)
        WHERE h.run_id=key AND h.revision=o.final_revision;
        IF expected.report_state IS DISTINCT FROM 'deleted' THEN
            RAISE EXCEPTION 'notice run tombstone is missing';
        END IF;
    END IF;
    SELECT (h.projection).* INTO saved FROM notice_run_origins o
    JOIN notice_run_history h ON h.run_id=o.run_id AND h.revision=o.final_revision AND h.user_id=o.user_id
    WHERE o.run_id=key AND o.user_id=owner AND o.final_transaction=pg_current_xact_id();
    IF NOT FOUND OR saved IS DISTINCT FROM expected
       OR EXISTS(SELECT 1 FROM notice_run_pending WHERE transaction_id=pg_current_xact_id() AND run_id=key) THEN
        RAISE EXCEPTION 'notice run acceptance is not finalized';
    END IF;
    RETURN NULL;
END;
$$;
CREATE CONSTRAINT TRIGGER notice_run_guard AFTER INSERT OR UPDATE OR DELETE ON runs
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION notice_guard_run();

CREATE FUNCTION notice_guard_evaluation() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE owner uuid; key uuid; sv text; cv text;
        expected notice_evaluation_projection; saved notice_evaluation_projection; e run_evaluations;
BEGIN
    key:=CASE WHEN TG_OP='DELETE' THEN OLD.run_id ELSE NEW.run_id END;
    sv:=CASE WHEN TG_OP='DELETE' THEN OLD.sim_version ELSE NEW.sim_version END;
    cv:=CASE WHEN TG_OP='DELETE' THEN OLD.content_version ELSE NEW.content_version END;
    SELECT user_id INTO owner FROM notice_evaluation_origins
        WHERE run_id=key AND sim_version=sv AND content_version=cv;
    IF owner IS NULL THEN
        SELECT user_id INTO owner FROM runs WHERE id=key;
        IF owner IS NULL THEN RETURN NULL; END IF;
    END IF;
    IF NOT EXISTS(SELECT 1 FROM users WHERE id=owner) THEN RETURN NULL; END IF;
    IF TG_OP='UPDATE' AND notice_project_evaluation(NEW) IS NOT DISTINCT FROM notice_project_evaluation(OLD) THEN RETURN NULL; END IF;
    SELECT * INTO e FROM run_evaluations WHERE run_id=key AND sim_version=sv AND content_version=cv;
    IF TG_OP='DELETE' THEN expected:=notice_project_evaluation(OLD,true);
    ELSIF FOUND THEN expected:=notice_project_evaluation(e);
    ELSE
        SELECT (h.projection).* INTO expected FROM notice_evaluation_history h
        JOIN notice_evaluation_origins o USING(run_id,sim_version,content_version,user_id)
        WHERE h.run_id=key AND h.sim_version=sv AND h.content_version=cv AND h.revision=o.final_revision;
        IF expected.status IS DISTINCT FROM 'deleted' THEN RAISE EXCEPTION 'notice evaluation tombstone is missing'; END IF;
    END IF;
    SELECT (h.projection).* INTO saved FROM notice_evaluation_origins o
    JOIN notice_evaluation_history h USING(run_id,sim_version,content_version,user_id)
    WHERE o.run_id=key AND o.sim_version=sv AND o.content_version=cv
      AND h.revision=o.final_revision AND o.final_transaction=pg_current_xact_id();
    IF NOT FOUND OR saved IS DISTINCT FROM expected
       OR EXISTS(SELECT 1 FROM notice_evaluation_pending WHERE transaction_id=pg_current_xact_id()
           AND run_id=key AND sim_version=sv AND content_version=cv) THEN
        RAISE EXCEPTION 'notice evaluation acceptance is not finalized';
    END IF;
    RETURN NULL;
END;
$$;
CREATE CONSTRAINT TRIGGER notice_evaluation_guard AFTER INSERT OR UPDATE OR DELETE ON run_evaluations
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION notice_guard_evaluation();

CREATE FUNCTION notice_history_immutable() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP='UPDATE' OR EXISTS(SELECT 1 FROM users WHERE id=OLD.user_id) THEN
        RAISE EXCEPTION 'notice history is immutable while its owner exists';
    END IF;
    RETURN NULL;
END;
$$;
CREATE CONSTRAINT TRIGGER notice_run_history_immutable AFTER UPDATE OR DELETE ON notice_run_history
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION notice_history_immutable();
CREATE CONSTRAINT TRIGGER notice_evaluation_history_immutable AFTER UPDATE OR DELETE ON notice_evaluation_history
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION notice_history_immutable();

CREATE FUNCTION notice_peer_epoch() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF ROW(NEW.public_profile,NEW.show_on_leaderboards,NEW.banned_until,NEW.deleted_at)
       IS DISTINCT FROM ROW(OLD.public_profile,OLD.show_on_leaderboards,OLD.banned_until,OLD.deleted_at) THEN
        INSERT INTO retention_notice_state(user_id,peer_visibility_epoch) VALUES(NEW.id,1)
        ON CONFLICT(user_id) DO UPDATE SET peer_visibility_epoch=retention_notice_state.peer_visibility_epoch+1;
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER notice_peer_epoch_guard AFTER UPDATE ON users
FOR EACH ROW EXECUTE FUNCTION notice_peer_epoch();

CREATE SEQUENCE notice_friendship_identity AS bigint MINVALUE 1 NO CYCLE;
CREATE TABLE friendship_incarnations (
    id bigint PRIMARY KEY DEFAULT nextval('notice_friendship_identity') CHECK (id>0),
    lower_user uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    upper_user uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    creation_revision bigint CHECK (creation_revision>=0),
    created_transaction xid8 NOT NULL,
    CHECK(lower_user<upper_user), UNIQUE(lower_user,upper_user)
);
INSERT INTO friendship_incarnations(lower_user,upper_user,creation_revision,created_transaction)
SELECT a.user_id,a.friend_id,0,pg_current_xact_id() FROM friends a
JOIN friends b ON b.user_id=a.friend_id AND b.friend_id=a.user_id
WHERE a.user_id<a.friend_id ORDER BY a.user_id,a.friend_id;
ALTER TABLE friends ADD COLUMN notice_incarnation bigint
    REFERENCES friendship_incarnations(id) ON DELETE CASCADE;
UPDATE friends f SET notice_incarnation=i.id FROM friendship_incarnations i
WHERE LEAST(f.user_id,f.friend_id)=i.lower_user AND GREATEST(f.user_id,f.friend_id)=i.upper_user;
CREATE TABLE notice_friendship_pending (
    transaction_id xid8 NOT NULL, incarnation bigint NOT NULL,
    PRIMARY KEY(transaction_id,incarnation)
);
CREATE FUNCTION notice_track_friendship() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP='INSERT' THEN
        PERFORM notice_before_write();
        IF NEW.creation_revision IS NOT NULL OR NEW.created_transaction<>pg_current_xact_id() THEN
            RAISE EXCEPTION 'new friendship requires final acceptance';
        END IF;
        INSERT INTO notice_friendship_pending VALUES(pg_current_xact_id(),NEW.id);
    ELSIF TG_OP='UPDATE' THEN
        IF ROW(NEW.id,NEW.lower_user,NEW.upper_user,NEW.created_transaction)
           IS DISTINCT FROM ROW(OLD.id,OLD.lower_user,OLD.upper_user,OLD.created_transaction)
           OR OLD.creation_revision IS NOT NULL OR NEW.creation_revision IS NULL THEN
            RAISE EXCEPTION 'friendship incarnation is immutable';
        END IF;
    ELSE
        DELETE FROM notice_friendship_pending WHERE transaction_id=pg_current_xact_id() AND incarnation=OLD.id;
        RETURN OLD;
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER notice_friendship_insert_track AFTER INSERT ON friendship_incarnations
FOR EACH ROW EXECUTE FUNCTION notice_track_friendship();
CREATE TRIGGER notice_friendship_change_track BEFORE UPDATE OR DELETE ON friendship_incarnations
FOR EACH ROW EXECUTE FUNCTION notice_track_friendship();
CREATE FUNCTION notice_guard_friendship() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE identity bigint; lo uuid; hi uuid; i friendship_incarnations;
BEGIN
    IF TG_TABLE_NAME='friends' THEN
        lo:=LEAST(COALESCE(NEW.user_id,OLD.user_id),COALESCE(NEW.friend_id,OLD.friend_id));
        hi:=GREATEST(COALESCE(NEW.user_id,OLD.user_id),COALESCE(NEW.friend_id,OLD.friend_id));
        identity:=CASE WHEN TG_OP='DELETE' THEN OLD.notice_incarnation ELSE NEW.notice_incarnation END;
        IF TG_OP='UPDATE' AND ROW(NEW.user_id,NEW.friend_id,NEW.notice_incarnation)
            IS DISTINCT FROM ROW(OLD.user_id,OLD.friend_id,OLD.notice_incarnation) THEN
            RAISE EXCEPTION 'friendship direction identity is immutable';
        END IF;
    ELSE
        lo:=COALESCE(NEW.lower_user,OLD.lower_user); hi:=COALESCE(NEW.upper_user,OLD.upper_user);
        identity:=COALESCE(NEW.id,OLD.id);
    END IF;
    IF NOT EXISTS(SELECT 1 FROM users WHERE id=lo) OR NOT EXISTS(SELECT 1 FROM users WHERE id=hi) THEN RETURN NULL; END IF;
    SELECT * INTO i FROM friendship_incarnations WHERE lower_user=lo AND upper_user=hi;
    IF NOT FOUND THEN
        IF EXISTS(SELECT 1 FROM friends WHERE (user_id=lo AND friend_id=hi) OR (user_id=hi AND friend_id=lo)) THEN
            RAISE EXCEPTION 'friendship removal must remove both directions';
        END IF;
        RETURN NULL;
    END IF;
    IF i.creation_revision IS NULL
       OR NOT EXISTS(SELECT 1 FROM friends WHERE user_id=lo AND friend_id=hi AND notice_incarnation=i.id)
       OR NOT EXISTS(SELECT 1 FROM friends WHERE user_id=hi AND friend_id=lo AND notice_incarnation=i.id) THEN
        RAISE EXCEPTION 'friendship requires one finalized two-way incarnation';
    END IF;
    IF i.created_transaction=pg_current_xact_id() AND (
        NOT EXISTS(SELECT 1 FROM notice_acceptance_clock WHERE singleton
            AND revision=i.creation_revision AND last_transaction=pg_current_xact_id())
        OR EXISTS(SELECT 1 FROM notice_friendship_pending
            WHERE transaction_id=pg_current_xact_id() AND incarnation=i.id)) THEN
        RAISE EXCEPTION 'friendship acceptance is not finalized';
    END IF;
    RETURN NULL;
END;
$$;
CREATE CONSTRAINT TRIGGER notice_friendship_guard AFTER INSERT OR UPDATE OR DELETE ON friendship_incarnations
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION notice_guard_friendship();
CREATE CONSTRAINT TRIGGER notice_friend_direction_guard AFTER INSERT OR UPDATE OR DELETE ON friends
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION notice_guard_friendship();

CREATE TYPE notice_best_projection AS (
    cost notice_metric, p99 notice_metric, parts notice_part_count,
    cost_run uuid, p99_run uuid, parts_run uuid
);
CREATE TABLE notice_record_sources (
    source_run_id uuid PRIMARY KEY REFERENCES runs(id) ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    rule smallint NOT NULL DEFAULT 1 CHECK(rule=1),
    acceptance_revision bigint CHECK(acceptance_revision>0),
    before_revision bigint CHECK(before_revision>=0),
    visibility_epoch bigint NOT NULL CHECK(visibility_epoch>=0),
    source_eligible boolean NOT NULL,
    level_ref text NOT NULL CHECK(octet_length(level_ref) BETWEEN 1 AND 512),
    seed text NOT NULL, sim_version text NOT NULL, content_version text NOT NULL,
    accepted_at timestamptz NOT NULL CHECK(isfinite(accepted_at)),
    new_cost notice_metric, new_p99 notice_metric, new_parts notice_part_count,
    phase text NOT NULL DEFAULT 'source' CHECK(phase IN ('source','friends','done','skipped')),
    source_cursor uuid, source_best notice_best_projection,
    improvement_mask smallint CHECK(improvement_mask BETWEEN 0 AND 7),
    friend_cursor uuid,
    recipient_id uuid, recipient_incarnation bigint CHECK(recipient_incarnation>0),
    recipient_record_generation bigint CHECK(recipient_record_generation>=0),
    recipient_digest_generation bigint CHECK(recipient_digest_generation>=0),
    recipient_bucket date CHECK(isfinite(recipient_bucket)),
    recipient_cursor uuid, recipient_best notice_best_projection,
    CHECK ((acceptance_revision IS NULL AND before_revision IS NULL)
        OR (acceptance_revision IS NOT NULL AND before_revision IS NOT NULL
            AND acceptance_revision=before_revision+1)),
    CHECK ((recipient_id IS NULL AND recipient_incarnation IS NULL AND recipient_record_generation IS NULL
        AND recipient_digest_generation IS NULL AND recipient_bucket IS NULL AND recipient_cursor IS NULL
        AND recipient_best IS NOT DISTINCT FROM NULL::notice_best_projection)
        OR (recipient_id IS NOT NULL AND recipient_incarnation IS NOT NULL
            AND recipient_bucket IS NOT NULL AND recipient_best IS DISTINCT FROM NULL::notice_best_projection
            AND (recipient_record_generation IS NOT NULL OR recipient_digest_generation IS NOT NULL)))
);
CREATE INDEX notice_record_sources_pending ON notice_record_sources(accepted_at,source_run_id)
WHERE phase IN ('source','friends');
CREATE TABLE notice_record_batches (
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    purpose text NOT NULL CHECK(purpose IN ('friendRecordNotices','friendDigest')),
    bucket date NOT NULL CHECK(isfinite(bucket)), generation bigint NOT NULL CHECK(generation>=0),
    first_created_at timestamptz NOT NULL CHECK(isfinite(first_created_at)),
    state text NOT NULL DEFAULT 'open' CHECK(state IN ('open','sealed','skipped')),
    PRIMARY KEY(user_id,purpose,bucket)
);
CREATE INDEX notice_record_batches_seal ON notice_record_batches(bucket,user_id,purpose) WHERE state='open';
CREATE TABLE notice_record_refs (
    user_id uuid NOT NULL, purpose text NOT NULL, bucket date NOT NULL,
    slot smallint NOT NULL CHECK(slot BETWEEN 0 AND 2),
    peer_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    visibility_epoch bigint NOT NULL CHECK(visibility_epoch>=0),
    incarnation bigint NOT NULL CHECK(incarnation>0),
    level_ref text NOT NULL CHECK(octet_length(level_ref) BETWEEN 1 AND 512),
    sim_version text NOT NULL, content_version text NOT NULL, seed text NOT NULL,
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
    CHECK ((old_cost IS NULL)=(old_cost_run IS NULL)),
    CHECK ((old_p99 IS NULL)=(old_p99_run IS NULL)),
    CHECK ((old_parts IS NULL)=(old_parts_run IS NULL)),
    CHECK ((target_cost IS NULL)=(target_cost_run IS NULL)),
    CHECK ((target_p99 IS NULL)=(target_p99_run IS NULL)),
    CHECK ((target_parts IS NULL)=(target_parts_run IS NULL)),
    PRIMARY KEY(user_id,purpose,bucket,slot) DEFERRABLE INITIALLY DEFERRED,
    UNIQUE(user_id,purpose,bucket,peer_id,level_ref),
    FOREIGN KEY(user_id,purpose,bucket) REFERENCES notice_record_batches ON DELETE CASCADE
);
CREATE INDEX notice_record_refs_peer ON notice_record_refs(peer_id);
-- Bounded point evidence: each reference has at most six selected run IDs.
-- Match the page reader's baseline, tombstone and evaluation precedence rules.
CREATE FUNCTION notice_history_metrics(owner uuid, key uuid, boundary bigint,
    target_level text, target_seed text, target_sim text, target_content text)
RETURNS double precision[] LANGUAGE plpgsql STABLE AS $$
DECLARE r notice_run_projection; e notice_evaluation_projection;
BEGIN
    IF boundary IS NULL OR boundary<0 OR boundary>(SELECT revision FROM notice_acceptance_clock WHERE singleton) THEN
        RAISE EXCEPTION 'invalid notice evidence boundary';
    END IF;
    SELECT (CASE WHEN o.run_id IS NULL THEN notice_project_run(current_run) ELSE h.projection END).*
    INTO r FROM runs current_run
    LEFT JOIN notice_run_origins o ON o.run_id=current_run.id AND o.user_id=owner
    LEFT JOIN LATERAL(SELECT rh.projection FROM notice_run_history rh
        WHERE rh.run_id=key AND rh.user_id=owner AND rh.revision<=boundary
        ORDER BY rh.revision DESC LIMIT 1) h ON true
    WHERE current_run.id=key AND current_run.user_id=owner;
    IF NOT FOUND OR r.level_ref IS DISTINCT FROM target_level OR r.mode NOT IN ('practice','ranked')
       OR r.verified IS DISTINCT FROM true OR r.report_state IS NULL OR r.report_state='deleted' THEN
        RETURN NULL;
    END IF;
    SELECT (CASE WHEN o.run_id IS NOT NULL THEN h.projection
        WHEN current_eval.run_id IS NOT NULL THEN notice_project_evaluation(current_eval) ELSE NULL END).*
    INTO e FROM (SELECT 1) anchor
    LEFT JOIN run_evaluations current_eval ON current_eval.run_id=key
        AND current_eval.sim_version=target_sim AND current_eval.content_version=target_content
    LEFT JOIN notice_evaluation_origins o ON o.run_id=key AND o.user_id=owner
        AND o.sim_version=target_sim AND o.content_version=target_content
    LEFT JOIN LATERAL(SELECT eh.projection FROM notice_evaluation_history eh
        WHERE eh.run_id=key AND eh.user_id=owner AND eh.sim_version=target_sim
        AND eh.content_version=target_content AND eh.revision<=boundary
        ORDER BY eh.revision DESC LIMIT 1) h ON true;
    IF e.status IN ('pass','fail','invalid') THEN
        IF e.status<>'pass' THEN RETURN NULL; END IF;
        RETURN ARRAY[e.cost::float8,e.p99::float8,e.parts::float8];
    END IF;
    IF r.sim_version IS DISTINCT FROM target_sim OR r.content_version IS DISTINCT FROM target_content
       OR r.seed IS DISTINCT FROM target_seed OR r.passed IS DISTINCT FROM true THEN RETURN NULL; END IF;
    RETURN ARRAY[r.cost::float8,r.p99::float8,r.parts::float8];
END;
$$;
CREATE FUNCTION notice_reference_owners() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE source notice_record_sources; evidence uuid; values_at_boundary float8[];
    old_ids uuid[]; target_ids uuid[]; old_values float8[]; target_values float8[]; metric integer;
BEGIN
    IF TG_OP='UPDATE' AND (to_jsonb(NEW)-'slot')=(to_jsonb(OLD)-'slot') THEN RETURN NEW; END IF;
    IF TG_OP='UPDATE' AND NEW.source_run_id=OLD.source_run_id THEN
        RAISE EXCEPTION 'notice reference retry must preserve all evidence';
    END IF;
    SELECT * INTO source FROM notice_record_sources WHERE source_run_id=NEW.source_run_id;
    IF NOT FOUND OR ROW(NEW.peer_id,NEW.source_revision,NEW.source_at,NEW.level_ref,NEW.seed,
        NEW.sim_version,NEW.content_version,NEW.visibility_epoch,NEW.source_cost,NEW.source_p99,NEW.source_parts)
        IS DISTINCT FROM ROW(source.user_id,source.acceptance_revision,source.accepted_at,source.level_ref,source.seed,
        source.sim_version,source.content_version,source.visibility_epoch,source.new_cost,source.new_p99,source.new_parts) THEN
        RAISE EXCEPTION 'notice source evidence mismatch';
    END IF;
    old_ids:=ARRAY[NEW.old_cost_run,NEW.old_p99_run,NEW.old_parts_run];
    target_ids:=ARRAY[NEW.target_cost_run,NEW.target_p99_run,NEW.target_parts_run];
    old_values:=ARRAY[NEW.old_cost::float8,NEW.old_p99::float8,NEW.old_parts::float8];
    target_values:=ARRAY[NEW.target_cost::float8,NEW.target_p99::float8,NEW.target_parts::float8];
    FOR metric IN 1..3 LOOP
        evidence:=old_ids[metric];
        IF evidence IS NOT NULL THEN
            values_at_boundary:=notice_history_metrics(NEW.peer_id,evidence,source.before_revision,
                source.level_ref,source.seed,source.sim_version,source.content_version);
            IF values_at_boundary IS NULL OR values_at_boundary[metric] IS DISTINCT FROM old_values[metric] THEN
                RAISE EXCEPTION 'notice prior source history mismatch';
            END IF;
        END IF;
        evidence:=target_ids[metric];
        IF evidence IS NOT NULL THEN
            values_at_boundary:=notice_history_metrics(NEW.user_id,evidence,source.before_revision,
                source.level_ref,source.seed,source.sim_version,source.content_version);
            IF values_at_boundary IS NULL OR values_at_boundary[metric] IS DISTINCT FROM target_values[metric] THEN
                RAISE EXCEPTION 'notice recipient history mismatch';
            END IF;
        END IF;
    END LOOP;
    RETURN NEW;
END;
$$;
CREATE TRIGGER notice_reference_owner_guard BEFORE INSERT OR UPDATE ON notice_record_refs
FOR EACH ROW EXECUTE FUNCTION notice_reference_owners();
CREATE TABLE notice_record_decisions (
    source_run_id uuid NOT NULL REFERENCES notice_record_sources(source_run_id) ON DELETE CASCADE,
    recipient_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    purpose text NOT NULL CHECK(purpose IN ('friendRecordNotices','friendDigest')),
    generation bigint NOT NULL CHECK(generation>=0), bucket date NOT NULL CHECK(isfinite(bucket)),
    before_revision bigint NOT NULL CHECK(before_revision>=0),
    result text NOT NULL CHECK(result IN ('selected','discarded','skipped')),
    reason text NOT NULL CHECK(reason IN ('crossed','outside_first_three','no_crossing','no_consent','changed','sealed','expired','invalid')),
    PRIMARY KEY(source_run_id,recipient_id,purpose)
);
ALTER TABLE retention_notices ADD COLUMN batch_purpose text,
    ADD CONSTRAINT retention_notices_batch_kind CHECK(
        (kind='reminderPaused' AND batch_purpose IS NULL)
        OR (kind='friendRecordBeaten' AND batch_purpose IS NOT NULL AND batch_purpose='friendRecordNotices')),
    ADD CONSTRAINT retention_notices_batch FOREIGN KEY(user_id,batch_purpose,bucket)
        REFERENCES notice_record_batches(user_id,purpose,bucket) ON DELETE CASCADE;
CREATE TABLE friend_digest_attempts (
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    week_start date NOT NULL CHECK(isfinite(week_start) AND EXTRACT(ISODOW FROM week_start)=1),
    generation bigint NOT NULL CHECK(generation>=0),
    prepared_at timestamptz NOT NULL CHECK(isfinite(prepared_at)),
    started_at timestamptz CHECK(isfinite(started_at) AND started_at>=prepared_at),
    completed_at timestamptz CHECK(isfinite(completed_at) AND completed_at>=started_at),
    state text NOT NULL CHECK(state IN ('pending','started','complete','skipped','uncertain')),
    CHECK((state IN ('pending','skipped') OR started_at IS NOT NULL)
        AND (state<>'complete' OR completed_at IS NOT NULL)),
    CHECK((state='complete')=(completed_at IS NOT NULL)),
    CHECK(state<>'pending' OR started_at IS NULL),
    PRIMARY KEY(user_id,week_start)
);

-- This is the last write call before commit. All account/source/lease locks
-- must already be held. Preparation and same-owner FK/job writes precede the
-- clock lock. Only at most64 prepared scalar entries are stamped under it.
CREATE FUNCTION notice_finalize_history(accepted_at timestamptz) RETURNS bigint
LANGUAGE plpgsql AS $$
DECLARE tx xid8:=pg_current_xact_id(); amount bigint; next_revision bigint; pending_row record; r runs;
BEGIN
    IF accepted_at IS NULL OR NOT isfinite(accepted_at) THEN RAISE EXCEPTION 'invalid notice acceptance time'; END IF;
    PERFORM notice_before_write();
    SELECT count(*) INTO amount FROM (
        SELECT 1 FROM notice_run_pending WHERE transaction_id=tx
        UNION ALL SELECT 1 FROM notice_evaluation_pending WHERE transaction_id=tx
        UNION ALL SELECT 1 FROM notice_friendship_pending WHERE transaction_id=tx LIMIT 65
    ) changed;
    IF amount=0 THEN RETURN NULL; END IF;
    IF amount>64 THEN RAISE EXCEPTION 'notice acceptance group is too large'; END IF;
    FOR pending_row IN SELECT * FROM notice_run_pending WHERE transaction_id=tx ORDER BY run_id LOOP
        SELECT * INTO r FROM runs WHERE id=pending_row.run_id;
        IF FOUND THEN
            IF r.user_id IS DISTINCT FROM pending_row.user_id THEN RAISE EXCEPTION 'notice owner changed before acceptance'; END IF;
            UPDATE notice_run_pending SET projection=notice_project_run(r) WHERE transaction_id=tx AND run_id=r.id;
            IF r.mode IN ('practice','ranked') AND r.verified AND r.report->>'pass'='true'
                AND r.content_version IS NOT NULL AND EXISTS(SELECT 1 FROM notice_run_origins
                    WHERE run_id=r.id AND NOT baseline AND created_transaction=tx) THEN
                INSERT INTO retention_notice_state(user_id) VALUES(r.user_id) ON CONFLICT DO NOTHING;
                INSERT INTO notice_record_sources(source_run_id,user_id,visibility_epoch,source_eligible,
                    level_ref,seed,sim_version,content_version,accepted_at,new_cost,new_p99,new_parts,source_best)
                SELECT r.id,r.user_id,s.peer_visibility_epoch,
                    u.public_profile AND u.show_on_leaderboards AND u.deleted_at IS NULL
                        AND (u.banned_until IS NULL OR u.banned_until<=accepted_at),
                    r.level_ref,r.seed,r.sim_version,r.content_version,accepted_at,
                    notice_metric_value(r.report,'costUsdMonth'),notice_metric_value(r.report,'p99Ms'),notice_parts_value(r.report),
                    ROW(NULL,NULL,NULL,NULL,NULL,NULL)::notice_best_projection
                FROM users u JOIN retention_notice_state s ON s.user_id=u.id WHERE u.id=r.user_id;
                INSERT INTO jobs(id,kind,payload,run_at,dedupe_key)
                VALUES(gen_random_uuid(),'notice.record.source',jsonb_build_object('runId',r.id),accepted_at,'notice.record.source:'||r.id::text);
            END IF;
        END IF;
    END LOOP;
    -- History FKs use only the already locked owners. No new account lock,
    -- job lock or source lookup follows the clock lock.
    UPDATE notice_acceptance_clock SET revision=notice_acceptance_clock.revision+1,last_transaction=tx
        WHERE singleton RETURNING notice_acceptance_clock.revision INTO next_revision;
    IF NOT FOUND THEN RAISE EXCEPTION 'notice acceptance policy is not visible'; END IF;
    INSERT INTO notice_run_history(run_id,revision,user_id,projection)
        SELECT run_id,next_revision,user_id,projection FROM notice_run_pending WHERE transaction_id=tx;
    INSERT INTO notice_evaluation_history(run_id,sim_version,content_version,revision,user_id,projection)
        SELECT run_id,sim_version,content_version,next_revision,user_id,projection
        FROM notice_evaluation_pending WHERE transaction_id=tx;
    UPDATE notice_run_origins o SET final_revision=next_revision,final_transaction=tx
        FROM notice_run_pending p WHERE p.transaction_id=tx AND p.run_id=o.run_id;
    UPDATE notice_evaluation_origins o SET final_revision=next_revision,final_transaction=tx
        FROM notice_evaluation_pending p WHERE p.transaction_id=tx AND p.run_id=o.run_id
            AND p.sim_version=o.sim_version AND p.content_version=o.content_version;
    UPDATE notice_record_sources s SET acceptance_revision=next_revision,before_revision=next_revision-1
        FROM notice_run_pending p WHERE p.transaction_id=tx AND p.run_id=s.source_run_id
            AND s.acceptance_revision IS NULL;
    UPDATE friendship_incarnations i SET creation_revision=next_revision
        FROM notice_friendship_pending p WHERE p.transaction_id=tx AND p.incarnation=i.id;
    DELETE FROM notice_run_pending WHERE transaction_id=tx;
    DELETE FROM notice_evaluation_pending WHERE transaction_id=tx;
    DELETE FROM notice_friendship_pending WHERE transaction_id=tx;
    RETURN next_revision;
END;
$$;

-- Every returned row advances the exact run-ID cursor, including a new run
-- after the fixed boundary (whose run_value is NULL). A baseline row is read
-- live only while it has no origin marker. Its first later mutation saves0.
CREATE FUNCTION notice_history_page(owner uuid, boundary bigint, after_run uuid,
                                   target_sim text, target_content text)
RETURNS TABLE(run_id uuid,run_value notice_run_projection,evaluation_value notice_evaluation_projection)
LANGUAGE plpgsql STABLE
-- Only this bounded reader uses these planner settings. The owner/run index
-- supplies key order directly; a full owner scan plus sort cannot replace it.
SET enable_sort=off SET enable_incremental_sort=off AS $$
BEGIN
    IF boundary<0 OR boundary>(SELECT revision FROM notice_acceptance_clock WHERE singleton)
       OR boundary IS NULL THEN RAISE EXCEPTION 'invalid notice history boundary'; END IF;
    -- The tuple range and owner upper bound select exactly one owner. Retain
    -- both sort keys so a generic plan cannot scan the global run-ID index and
    -- discard another owner's history before it finds this owner's first key.
    RETURN QUERY WITH keys AS MATERIALIZED (
        SELECT key FROM (
            (SELECT r.id AS key FROM runs r
                WHERE r.user_id IS NOT NULL AND (r.user_id,r.id)>=(owner,COALESCE(after_run,'00000000-0000-0000-0000-000000000000'::uuid))
                AND r.user_id<=owner AND (after_run IS NULL OR r.id>after_run)
                ORDER BY r.user_id,r.id LIMIT 256)
            UNION
            (SELECT o.run_id AS key FROM notice_run_origins o
                WHERE (o.user_id,o.run_id)>=(owner,COALESCE(after_run,'00000000-0000-0000-0000-000000000000'::uuid))
                AND o.user_id<=owner AND (after_run IS NULL OR o.run_id>after_run)
                ORDER BY o.user_id,o.run_id LIMIT 256)
        ) candidate ORDER BY key LIMIT 256
    )
    SELECT k.key,
        CASE WHEN o.run_id IS NULL THEN notice_project_run(r.value) ELSE h.projection END,
        CASE WHEN eo.run_id IS NOT NULL THEN eh.projection
             WHEN (e.value).run_id IS NOT NULL THEN notice_project_evaluation(e.value) ELSE NULL END
    FROM keys k
    -- A page limit alone does not bound joins. These point limits prevent a
    -- generic plan from hashing every owner row after finding 256 keys.
    LEFT JOIN LATERAL(SELECT current_run AS value FROM runs current_run
        WHERE current_run.id=k.key AND current_run.user_id=owner LIMIT 1) r ON true
    LEFT JOIN LATERAL(SELECT origin.run_id FROM notice_run_origins origin
        WHERE origin.run_id=k.key AND origin.user_id=owner LIMIT 1) o ON true
    LEFT JOIN LATERAL(SELECT rh.projection FROM notice_run_history rh
        WHERE rh.run_id=k.key AND rh.user_id=owner AND rh.revision<=boundary
        ORDER BY rh.revision DESC LIMIT 1) h ON true
    LEFT JOIN LATERAL(SELECT current_evaluation AS value FROM run_evaluations current_evaluation
        WHERE current_evaluation.run_id=k.key AND current_evaluation.sim_version=target_sim
            AND current_evaluation.content_version=target_content LIMIT 1) e ON true
    LEFT JOIN LATERAL(SELECT origin.run_id FROM notice_evaluation_origins origin
        WHERE origin.run_id=k.key AND origin.user_id=owner
            AND origin.sim_version=target_sim AND origin.content_version=target_content LIMIT 1) eo ON true
    LEFT JOIN LATERAL(SELECT ev.projection FROM notice_evaluation_history ev
        WHERE ev.run_id=k.key AND ev.user_id=owner AND ev.sim_version=target_sim
            AND ev.content_version=target_content AND ev.revision<=boundary
        ORDER BY ev.revision DESC LIMIT 1) eh ON true
    ORDER BY k.key;
END;
$$;

CREATE FUNCTION notice_source_identity() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF ROW(NEW.source_run_id,NEW.user_id,NEW.rule,NEW.visibility_epoch,NEW.source_eligible,
           NEW.level_ref,NEW.seed,NEW.sim_version,NEW.content_version,NEW.accepted_at,
           NEW.new_cost,NEW.new_p99,NEW.new_parts)
       IS DISTINCT FROM ROW(OLD.source_run_id,OLD.user_id,OLD.rule,OLD.visibility_epoch,OLD.source_eligible,
           OLD.level_ref,OLD.seed,OLD.sim_version,OLD.content_version,OLD.accepted_at,
           OLD.new_cost,OLD.new_p99,OLD.new_parts)
       OR (OLD.acceptance_revision IS NOT NULL AND ROW(NEW.acceptance_revision,NEW.before_revision)
           IS DISTINCT FROM ROW(OLD.acceptance_revision,OLD.before_revision)) THEN
        RAISE EXCEPTION 'notice source identity is immutable';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER notice_source_identity_guard BEFORE UPDATE ON notice_record_sources
FOR EACH ROW EXECUTE FUNCTION notice_source_identity();
CREATE FUNCTION notice_source_finalized() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM notice_record_sources s WHERE s.source_run_id=NEW.source_run_id
        AND (s.acceptance_revision IS NULL OR NOT EXISTS(
            SELECT 1 FROM notice_run_history h WHERE h.run_id=s.source_run_id
            AND h.user_id=s.user_id AND h.revision=s.acceptance_revision))) THEN
        RAISE EXCEPTION 'notice source acceptance is not finalized';
    END IF;
    RETURN NULL;
END;
$$;
CREATE CONSTRAINT TRIGGER notice_source_finalized_guard AFTER INSERT ON notice_record_sources
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION notice_source_finalized();

-- Cascades remove stored owner/peer rows. The real deletion helper also clears
-- the one active recipient cursor and any prepared transaction records. An old
-- deletion writer may not leave those private references behind.
CREATE FUNCTION notice_account_cleanup_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM notice_record_sources WHERE user_id=OLD.id OR recipient_id=OLD.id)
       OR EXISTS(SELECT 1 FROM notice_record_refs WHERE user_id=OLD.id OR peer_id=OLD.id)
       OR EXISTS(SELECT 1 FROM notice_record_decisions WHERE recipient_id=OLD.id)
       OR EXISTS(SELECT 1 FROM notice_run_history WHERE user_id=OLD.id)
       OR EXISTS(SELECT 1 FROM notice_evaluation_history WHERE user_id=OLD.id)
       OR EXISTS(SELECT 1 FROM notice_run_pending WHERE user_id=OLD.id)
       OR EXISTS(SELECT 1 FROM notice_evaluation_pending WHERE user_id=OLD.id) THEN
        RAISE EXCEPTION 'account deletion needs private notice cleanup';
    END IF;
    RETURN NULL;
END;
$$;
CREATE CONSTRAINT TRIGGER notice_account_cleanup AFTER DELETE ON users
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION notice_account_cleanup_guard();
