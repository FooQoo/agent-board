-- Links a work item started from the board to what started it, and keeps how its run ended.
-- A run started from a card names that card (`task_id`). A planning run started from a request
-- that has no card names the request (`request_id`). A row has exactly one of the two.
CREATE TABLE board_runs (
    work_id INTEGER PRIMARY KEY REFERENCES work_items(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    task_id INTEGER,
    request_id TEXT CHECK (request_id IS NULL OR trim(request_id) <> ''),
    -- The first instruction of a request's planning run; empty for a card's run.
    brief TEXT NOT NULL DEFAULT '',
    -- What the board held when the run was linked (opaque to the store), so the run's own
    -- epics and tasks can be told from the ones that existed before; empty for a card's run.
    baseline TEXT NOT NULL DEFAULT '',
    linked_at INTEGER NOT NULL DEFAULT (CAST(strftime('%s', 'now') AS INTEGER)),
    ended_at INTEGER,
    exit_code INTEGER,
    denied_tools TEXT NOT NULL DEFAULT '',
    CHECK ((task_id IS NULL) <> (request_id IS NULL))
) STRICT;
CREATE INDEX board_runs_by_task ON board_runs (project_id, task_id, work_id);
-- A request starts one planning run: a second start is refused by the store itself.
CREATE UNIQUE INDEX board_runs_by_request ON board_runs (project_id, request_id)
    WHERE request_id IS NOT NULL;
