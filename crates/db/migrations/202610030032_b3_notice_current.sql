-- Current scalar results are useful only while their owner's source generation
-- is unchanged. Source pending rows change before the final acceptance clock.
CREATE TABLE notice_owner_generations (
    user_id uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    generation bigint NOT NULL DEFAULT 0 CHECK(generation>=0)
);
INSERT INTO notice_owner_generations(user_id) SELECT id FROM users;

CREATE FUNCTION notice_current_new_owner() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO notice_owner_generations(user_id) VALUES(NEW.id);
    RETURN NEW;
END;
$$;
CREATE TRIGGER notice_current_new_owner AFTER INSERT ON users
FOR EACH ROW EXECUTE FUNCTION notice_current_new_owner();

CREATE FUNCTION notice_current_generation_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM notice_before_write();
    IF TG_OP='INSERT' THEN
        IF NEW.generation<>0 THEN RAISE EXCEPTION 'notice generation must start at zero'; END IF;
    ELSIF NEW.user_id IS DISTINCT FROM OLD.user_id OR NEW.generation<>OLD.generation+1 THEN
        RAISE EXCEPTION 'notice generation must advance once';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER notice_current_generation_guard BEFORE INSERT OR UPDATE ON notice_owner_generations
FOR EACH ROW EXECUTE FUNCTION notice_current_generation_guard();

CREATE FUNCTION notice_current_generation_delete_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM users WHERE id=OLD.user_id) THEN
        RAISE EXCEPTION 'notice generation requires account deletion';
    END IF;
    RETURN OLD;
END;
$$;
CREATE CONSTRAINT TRIGGER notice_current_generation_delete_guard
AFTER DELETE ON notice_owner_generations DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION notice_current_generation_delete_guard();

CREATE FUNCTION notice_current_source_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP='UPDATE' THEN
        IF NEW.user_id IS DISTINCT FROM OLD.user_id THEN
            RAISE EXCEPTION 'notice pending owner is immutable';
        END IF;
        IF NEW.projection IS NOT DISTINCT FROM OLD.projection THEN RETURN NEW; END IF;
    END IF;
    -- This also rejects direct pending edits after final acceptance. No DELETE
    -- trigger is installed: finalization deletes pending rows after that fence.
    PERFORM notice_before_write();
    UPDATE notice_owner_generations SET generation=generation+1 WHERE user_id=NEW.user_id;
    IF NOT FOUND THEN RAISE EXCEPTION 'notice owner generation is missing'; END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER notice_current_run_change AFTER INSERT OR UPDATE ON notice_run_pending
FOR EACH ROW EXECUTE FUNCTION notice_current_source_change();
CREATE TRIGGER notice_current_evaluation_change AFTER INSERT OR UPDATE ON notice_evaluation_pending
FOR EACH ROW EXECUTE FUNCTION notice_current_source_change();

CREATE TABLE notice_current_checkpoints (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    level_ref text NOT NULL CHECK(octet_length(level_ref) BETWEEN 1 AND 512),
    seed text NOT NULL CHECK(seed ~ '^(0|[1-9][0-9]{0,19})$'
        AND seed::numeric<=18446744073709551615),
    sim_version text NOT NULL CHECK(octet_length(sim_version) BETWEEN 1 AND 128),
    content_version text NOT NULL CHECK(octet_length(content_version) BETWEEN 1 AND 128),
    authority_hash bytea NOT NULL CHECK(octet_length(authority_hash)=32),
    owner_generation bigint NOT NULL CHECK(owner_generation>=0),
    boundary bigint NOT NULL CHECK(boundary>=0),
    scan_token uuid NOT NULL,
    page_no bigint NOT NULL DEFAULT 0 CHECK(page_no>=0),
    after_run uuid,
    best notice_best_projection NOT NULL,
    state text NOT NULL DEFAULT 'scanning' CHECK(state IN ('scanning','ready')),
    updated_at timestamptz NOT NULL CHECK(isfinite(updated_at)),
    CHECK(((best).cost IS NULL)=((best).cost_run IS NULL)),
    CHECK(((best).p99 IS NULL)=((best).p99_run IS NULL)),
    CHECK(((best).parts IS NULL)=((best).parts_run IS NULL)),
    UNIQUE(user_id,level_ref,seed,sim_version,content_version,authority_hash)
);

CREATE FUNCTION notice_current_checkpoint_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM notice_before_write();
    IF EXISTS(SELECT 1 FROM notice_run_pending WHERE transaction_id=pg_current_xact_id())
        OR EXISTS(SELECT 1 FROM notice_evaluation_pending WHERE transaction_id=pg_current_xact_id()) THEN
        RAISE EXCEPTION 'notice current scan cannot use unaccepted source writes';
    END IF;
    IF TG_OP='UPDATE' AND ROW(NEW.id,NEW.user_id,NEW.level_ref,NEW.seed,
        NEW.sim_version,NEW.content_version,NEW.authority_hash)
        IS DISTINCT FROM ROW(OLD.id,OLD.user_id,OLD.level_ref,OLD.seed,
        OLD.sim_version,OLD.content_version,OLD.authority_hash) THEN
        RAISE EXCEPTION 'notice current target is immutable';
    END IF;
    IF NEW.owner_generation IS DISTINCT FROM
        (SELECT generation FROM notice_owner_generations WHERE user_id=NEW.user_id)
        OR NEW.boundary>(SELECT revision FROM notice_acceptance_clock WHERE singleton) THEN
        RAISE EXCEPTION 'notice current boundary is stale';
    END IF;
    IF TG_OP='INSERT' OR NEW.scan_token IS DISTINCT FROM OLD.scan_token THEN
        IF NEW.page_no<>0 OR NEW.after_run IS NOT NULL OR NEW.state<>'scanning'
            OR NEW.best IS DISTINCT FROM ROW(NULL,NULL,NULL,NULL,NULL,NULL)::notice_best_projection THEN
            RAISE EXCEPTION 'notice current scan must start empty';
        END IF;
        IF TG_OP='UPDATE' AND (NEW.owner_generation<=OLD.owner_generation OR NEW.boundary<OLD.boundary) THEN
            RAISE EXCEPTION 'notice current restart requires a new generation';
        END IF;
    ELSE
        IF OLD.state<>'scanning' OR NEW.page_no<>OLD.page_no+1
            OR NEW.owner_generation<>OLD.owner_generation OR NEW.boundary<>OLD.boundary
            OR (OLD.after_run IS NOT NULL AND (NEW.after_run IS NULL OR NEW.after_run<OLD.after_run))
            OR (NEW.state='scanning' AND (NEW.after_run IS NULL OR NEW.after_run IS NOT DISTINCT FROM OLD.after_run)) THEN
            RAISE EXCEPTION 'notice current page is out of order';
        END IF;
        IF ((OLD.best).cost IS NOT NULL AND ((NEW.best).cost IS NULL
                OR ROW((NEW.best).cost,(NEW.best).cost_run)>ROW((OLD.best).cost,(OLD.best).cost_run)))
            OR ((OLD.best).p99 IS NOT NULL AND ((NEW.best).p99 IS NULL
                OR ROW((NEW.best).p99,(NEW.best).p99_run)>ROW((OLD.best).p99,(OLD.best).p99_run)))
            OR ((OLD.best).parts IS NOT NULL AND ((NEW.best).parts IS NULL
                OR ROW((NEW.best).parts,(NEW.best).parts_run)>ROW((OLD.best).parts,(OLD.best).parts_run))) THEN
            RAISE EXCEPTION 'notice current page lost prior evidence';
        END IF;
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER notice_current_checkpoint_guard BEFORE INSERT OR UPDATE ON notice_current_checkpoints
FOR EACH ROW EXECUTE FUNCTION notice_current_checkpoint_guard();
