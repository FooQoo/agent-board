-- When a person asked to stop the run, so that its end is a stop and not a failure to retry.
ALTER TABLE board_runs ADD COLUMN stopped_at INTEGER;
