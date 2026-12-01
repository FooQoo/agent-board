-- What a run that resumes a saved session says if the resume fails: the work of the earlier
-- runs, which the new session the retry opens starts with. Empty for a run that does not resume.
ALTER TABLE board_runs ADD COLUMN resume_fallback TEXT NOT NULL DEFAULT '';
