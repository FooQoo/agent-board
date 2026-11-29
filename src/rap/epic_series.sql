-- The series of an epic: its Todo cards run one after another in wave order. One row per epic,
-- written when a person starts or stops the series and by the driver as it goes, so a restart
-- continues from the stored state and the run states.
CREATE TABLE epic_series (
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    epic_id TEXT NOT NULL CHECK (trim(epic_id) <> ''),
    state TEXT NOT NULL CHECK (state IN ('running', 'stopped')),
    -- The cards the series has started, comma separated; a card is never started twice.
    started_cards TEXT NOT NULL DEFAULT '',
    stop_kind TEXT,
    stop_task_id INTEGER,
    stop_message TEXT,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (project_id, epic_id)
) STRICT;
