-- `seed_paths` only counts when a person set it: otherwise the well-known dependency folders
-- that git ignores are seeded automatically. An explicit empty list seeds nothing.
ALTER TABLE board_worktree_projects ADD COLUMN seed_explicit INTEGER NOT NULL DEFAULT 0;
