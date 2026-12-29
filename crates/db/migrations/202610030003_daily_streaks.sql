CREATE TABLE daily_streaks (
    user_id uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    current_streak integer NOT NULL DEFAULT 0 CHECK(current_streak>=0),
    best_streak integer NOT NULL DEFAULT 0 CHECK(best_streak>=0),
    last_pass_date date,
    freezes smallint NOT NULL DEFAULT 0 CHECK(freezes BETWEEN 0 AND 2)
);
