-- Private guest claims never enter this table. Only native verified passes do.
CREATE TABLE verified_level_bests (
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    level_ref text NOT NULL,
    cost double precision NOT NULL,
    p99 double precision NOT NULL,
    parts integer NOT NULL,
    stars smallint NOT NULL CHECK(stars BETWEEN 1 AND 3),
    best_run_id uuid NOT NULL REFERENCES runs,
    updated_at timestamptz NOT NULL,
    PRIMARY KEY(user_id,level_ref)
);
CREATE INDEX verified_level_cost ON verified_level_bests(level_ref,cost);
CREATE INDEX verified_level_p99 ON verified_level_bests(level_ref,p99);
CREATE INDEX verified_level_parts ON verified_level_bests(level_ref,parts);
