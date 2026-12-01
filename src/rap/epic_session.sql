-- The run of an epic belongs to the epic, not to the last card it has to do. `run_key` is the
-- number the epic's run goes by in the tables that key a run by a card number (`board_runs`,
-- `board_worktrees`): a negative number no card has, given once and never reused, so the run, its
-- worktree, and its logs outlive every card of the epic. The earlier rows, which named a card,
-- are dropped.
DROP TABLE epic_runs;
CREATE TABLE epic_runs (
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    epic_id TEXT NOT NULL CHECK (trim(epic_id) <> ''),
    run_key INTEGER NOT NULL UNIQUE CHECK (run_key < 0),
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (project_id, epic_id)
) STRICT;
