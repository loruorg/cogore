-- Keep explicit Path controls with their immutable run. Old run rows stay unchanged.
CREATE TABLE run_path_inputs (
    run_id uuid PRIMARY KEY REFERENCES runs(id) ON DELETE CASCADE,
    selection jsonb NOT NULL CHECK (
        jsonb_typeof(selection) = 'object'
        AND octet_length(selection::text) <= 65536
    )
);
