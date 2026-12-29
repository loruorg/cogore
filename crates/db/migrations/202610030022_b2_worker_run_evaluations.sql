-- Keep source runs and historical competitions immutable.
CREATE TABLE run_evaluations (
    run_id uuid NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
    sim_version text NOT NULL CHECK (octet_length(sim_version) BETWEEN 1 AND 128),
    content_version text NOT NULL CHECK (octet_length(content_version) BETWEEN 1 AND 128),
    status text NOT NULL CHECK (status IN ('pass','fail','invalid')),
    report jsonb,
    input_hash bytea,
    invalid_reason text,
    evaluated_at timestamptz NOT NULL,
    PRIMARY KEY(run_id,sim_version,content_version),
    CHECK ((status='invalid' AND report IS NULL AND input_hash IS NULL
            AND invalid_reason IS NOT NULL AND invalid_reason IN ('invalid_input','unsupported_input','invalid_board','invalid_saved_input'))
        OR (status IN ('pass','fail') AND report IS NOT NULL
            AND jsonb_typeof(report)='object' AND input_hash IS NOT NULL
            AND octet_length(input_hash)=32 AND invalid_reason IS NULL
            AND (report->>'simVersion') IS NOT DISTINCT FROM sim_version
            AND (report->>'pass') IS NOT DISTINCT FROM CASE status WHEN 'pass' THEN 'true' ELSE 'false' END))
);

-- One exact-version source for current campaign ranks and solution gates.
-- Evaluation takes precedence, including a failed or invalid result.
CREATE FUNCTION campaign_run_results(target_level text, target_seed text,
                                     target_sim text, target_content text)
RETURNS TABLE(run_id uuid, report jsonb) LANGUAGE sql STABLE AS $$
    SELECT r.id, CASE WHEN e.run_id IS NOT NULL THEN e.report ELSE r.report END
    FROM runs r LEFT JOIN run_evaluations e ON e.run_id=r.id
        AND e.sim_version=target_sim AND e.content_version=target_content
    WHERE r.level_ref=target_level AND r.mode IN ('practice','ranked') AND r.verified
      AND ((e.run_id IS NOT NULL AND e.status='pass')
        OR (e.run_id IS NULL AND r.sim_version=target_sim
            AND r.content_version=target_content AND r.seed=target_seed
            AND r.report->>'pass'='true'))
$$;
