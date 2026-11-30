-- One git worktree per board card, so cards run in parallel. A card whose repository cannot
-- have worktrees keeps a `shared` row that names the repository folder itself and says why.
CREATE TABLE board_worktrees (
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    task_id INTEGER NOT NULL,
    path TEXT NOT NULL,
    branch TEXT NOT NULL DEFAULT '',
    base_ref TEXT NOT NULL DEFAULT '',
    base_sha TEXT NOT NULL DEFAULT '',
    repo_root TEXT NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('worktree', 'shared')),
    state TEXT NOT NULL CHECK (state IN
        ('creating', 'ready', 'in_use', 'retained', 'removing', 'removed', 'failed')),
    -- Why a card shares the repository folder; empty for a worktree.
    reason TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL DEFAULT (CAST(strftime('%s', 'now') AS INTEGER)),
    retained_until INTEGER,
    PRIMARY KEY (project_id, task_id)
) STRICT;
