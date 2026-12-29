-- The shared playhead can move back only through previously executed ticks.
ALTER TABLE room_runs ADD COLUMN max_tick integer NOT NULL DEFAULT 0 CHECK(max_tick>=0);
UPDATE room_runs SET max_tick=tick;
