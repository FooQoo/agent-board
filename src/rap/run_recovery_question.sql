-- The question the board raised when automatic recovery gave up on an owner, so that the answer
-- can be traced back to the run it is about. Only the row of kind `raised` holds one.
ALTER TABLE board_recovery ADD COLUMN question_id TEXT NOT NULL DEFAULT '';
