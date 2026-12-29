CREATE TABLE run_idempotency (
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    request_key text NOT NULL CHECK (octet_length(request_key) BETWEEN 1 AND 128),
    body_hash bytea NOT NULL,
    response_status smallint NOT NULL,
    response_body jsonb NOT NULL,
    created_at timestamptz NOT NULL,
    PRIMARY KEY(user_id,request_key)
);
