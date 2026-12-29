-- The webhook never stores the message, sender profile or link token.
CREATE TABLE telegram_updates (
    update_id bigint PRIMARY KEY,
    received_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX telegram_updates_age ON telegram_updates(received_at);

CREATE TABLE telegram_links (
    user_id uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    token_hash bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    expires_at timestamptz NOT NULL
);

-- Zero is the public channel. Negative ids are transient group destinations.
CREATE TABLE telegram_chats (
    chat_id bigint PRIMARY KEY,
    user_id uuid UNIQUE REFERENCES users ON DELETE CASCADE,
    hour_utc smallint CHECK (hour_utc BETWEEN 0 AND 23),
    subject text CHECK (subject IN ('all','ai','systems')),
    last_day date,
    next_send timestamptz NOT NULL DEFAULT now(),
    touched_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (chat_id, user_id),
    CHECK ((subject IS NULL) = (hour_utc IS NULL)),
    CHECK (chat_id > 0 OR (user_id IS NULL AND hour_utc IS NULL))
);
CREATE INDEX telegram_chats_hour ON telegram_chats(hour_utc,last_day) WHERE hour_utc IS NOT NULL;
INSERT INTO telegram_chats(chat_id) VALUES(0);

CREATE TABLE telegram_queue (
    id uuid PRIMARY KEY,
    chat_id bigint NOT NULL REFERENCES telegram_chats ON DELETE CASCADE,
    action text NOT NULL CHECK (action IN
        ('welcome','quiz','daily','topics','hours','confirmed','linked','invalid','unlinked','stopped')),
    subject text CHECK (subject IN ('all','ai','systems')),
    day date,
    attempts smallint NOT NULL DEFAULT 0,
    ready_at timestamptz DEFAULT now(),
    expires_at timestamptz NOT NULL,
    CHECK ((action = 'daily') = (day IS NOT NULL)),
    UNIQUE(chat_id,day)
);
CREATE INDEX telegram_queue_due ON telegram_queue(ready_at,id) WHERE ready_at IS NOT NULL;

-- Global backoff and dispatch spacing apply across rolling worker upgrades.
CREATE TABLE telegram_rate (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    next_send timestamptz NOT NULL DEFAULT now()
);
INSERT INTO telegram_rate DEFAULT VALUES;

CREATE TABLE telegram_polls (
    poll_id text PRIMARY KEY,
    chat_id bigint NOT NULL,
    user_id uuid NOT NULL,
    question_id integer NOT NULL,
    day date NOT NULL,
    expires_at timestamptz NOT NULL,
    FOREIGN KEY (chat_id,user_id) REFERENCES telegram_chats(chat_id,user_id) ON DELETE CASCADE
);
CREATE INDEX telegram_polls_expiry ON telegram_polls(expires_at);
