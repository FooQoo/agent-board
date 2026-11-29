-- Links a work item started from a board task to that task, and keeps how its run ended.
CREATE TABLE board_runs (
    work_id INTEGER PRIMARY KEY REFERENCES work_items(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    task_id INTEGER NOT NULL,
    ended_at INTEGER,
    exit_code INTEGER,
    denied_tools TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX board_runs_by_task ON board_runs (project_id, task_id, work_id);
