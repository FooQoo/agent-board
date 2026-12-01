-- A request's planning run can be resumed, or started again with the earlier runs' log, so a
-- request owns more than one run, one after the other. The store no longer refuses a second one
-- (the board still starts a plan once); the runs of a request are found by this index.
DROP INDEX board_runs_by_request;
CREATE INDEX board_runs_by_request ON board_runs (project_id, request_id, work_id)
    WHERE request_id IS NOT NULL;
