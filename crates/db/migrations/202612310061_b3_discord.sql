-- The Discord user ID is the only thing that a connection keeps. The access token is never stored.
CREATE TABLE discord_links (
    user_id uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    discord_id bigint NOT NULL UNIQUE,
    path text CHECK (octet_length(path) <= 64),
    -- The path role that the bot gave last, and when to try the next change.
    role_path text CHECK (octet_length(role_path) <= 64),
    role_due timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE discord_flows (
    user_id uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    state_hash bytea NOT NULL CHECK (octet_length(state_hash) = 32),
    verifier text NOT NULL,
    expires_at timestamptz NOT NULL
);

-- A quiz has the ID of the interaction that started it, so a repeated request starts one quiz.
CREATE TABLE discord_quizzes (
    id bigint PRIMARY KEY,
    host bigint NOT NULL,
    questions integer[] NOT NULL CHECK (cardinality(questions) BETWEEN 1 AND 10),
    position smallint NOT NULL DEFAULT 0,
    revealed boolean NOT NULL DEFAULT false,
    expires_at timestamptz NOT NULL
);
CREATE INDEX discord_quizzes_expiry ON discord_quizzes(expires_at);
CREATE TABLE discord_quiz_answers (
    quiz_id bigint NOT NULL REFERENCES discord_quizzes ON DELETE CASCADE,
    position smallint NOT NULL,
    member bigint NOT NULL,
    choice smallint NOT NULL CHECK (choice BETWEEN 0 AND 2),
    PRIMARY KEY (quiz_id, position, member)
);
CREATE INDEX discord_quiz_answers_member ON discord_quiz_answers(member);

-- One post of each kind a day. NULL ready_at means that nothing is left to send.
CREATE TABLE discord_posts (
    kind text NOT NULL CHECK (kind IN ('daily','news')),
    day date NOT NULL,
    body text NOT NULL,
    attempts smallint NOT NULL DEFAULT 0,
    ready_at timestamptz DEFAULT now(),
    PRIMARY KEY (kind, day)
);

-- Lessons, labs and releases that the server already knows.
CREATE TABLE discord_known (item text PRIMARY KEY);
