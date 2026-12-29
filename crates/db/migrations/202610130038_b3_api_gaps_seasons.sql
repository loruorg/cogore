-- RET-16: season standings. A season has 12 weeks. The score is the mean of the
-- best 20 Daily percentiles (0 is first, 100 is last; a missing day counts 100).
-- The worker replaces the rows of the open season each day and marks the last
-- run after the season ends as final.
CREATE TABLE season_standings (
    season integer NOT NULL CHECK (season > 0),
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    score double precision NOT NULL CHECK (score BETWEEN 0 AND 100),
    days integer NOT NULL CHECK (days > 0),
    rank integer NOT NULL CHECK (rank > 0),
    players integer NOT NULL CHECK (players >= rank),
    final boolean NOT NULL,
    updated_at timestamptz NOT NULL CHECK (isfinite(updated_at)),
    PRIMARY KEY (season, user_id)
);
CREATE INDEX season_standings_user ON season_standings(user_id, season DESC);

-- RET-17: weekly goal of 3 or 5 active days. No row means off.
CREATE TABLE weekly_goals (
    user_id uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    days smallint NOT NULL CHECK (days IN (3, 5)),
    updated_at timestamptz NOT NULL CHECK (isfinite(updated_at))
);

-- RET-17: up to 3 rivals, chosen from friends. Reads join `friends`, so an
-- ended friendship hides the rival at once.
CREATE TABLE rivals (
    user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    rival_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL CHECK (isfinite(created_at)),
    PRIMARY KEY (user_id, rival_id),
    CHECK (user_id <> rival_id)
);
CREATE INDEX rivals_rival ON rivals(rival_id);
