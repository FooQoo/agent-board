-- The run of an epic: the card whose board run holds the epic's parent session. It replaces the
-- series of an epic, which started its cards one by one. One row per epic. The epic has no agent
-- of its own: its cards share one, and the run takes it from them.
DROP TABLE epic_series;
CREATE TABLE epic_runs (
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    epic_id TEXT NOT NULL CHECK (trim(epic_id) <> ''),
    anchor_task_id INTEGER,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (project_id, epic_id)
) STRICT;
