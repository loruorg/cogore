-- Keep public document ids reserved after account deletion. A later claim must
-- never attach a new owner to an old Redis update stream or delayed cleanup job.
CREATE TABLE board_ids (id text PRIMARY KEY CHECK (id ~ '^[0-9A-Za-z]{12}$'));
INSERT INTO board_ids(id) SELECT id FROM boards;
