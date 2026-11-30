-- What a new worktree needs before a card runs in it, and how many may exist.
-- The last setup command's exit code and output stay on the worktree's row.
ALTER TABLE board_worktrees ADD COLUMN setup_exit INTEGER;
ALTER TABLE board_worktrees ADD COLUMN setup_log TEXT NOT NULL DEFAULT '';

-- One row. `max_worktrees` is NULL for the default: the execution limit plus two.
CREATE TABLE board_worktree_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    max_worktrees INTEGER CHECK (max_worktrees IS NULL OR max_worktrees > 0)
) STRICT;
INSERT INTO board_worktree_settings (id) VALUES (1);

-- Per project: a command run once in each new worktree, and the ignored folders (such as
-- `node_modules`) copied into it from the project's folder, one relative path per line.
CREATE TABLE board_worktree_projects (
    project_id TEXT PRIMARY KEY CHECK (trim(project_id) <> ''),
    setup_command TEXT NOT NULL DEFAULT '',
    setup_timeout_seconds INTEGER NOT NULL DEFAULT 600 CHECK (setup_timeout_seconds > 0),
    seed_paths TEXT NOT NULL DEFAULT ''
) STRICT;
