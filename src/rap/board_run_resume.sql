-- When a run that resumed a saved session failed before the provider reported the session:
-- the session could not be resumed, so the next run of the card starts a new one.
ALTER TABLE board_runs ADD COLUMN resume_failed_at INTEGER;
