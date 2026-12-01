-- A planning run that also carries a small request through to implementation: when it ends well
-- the board starts the one card it made. `implement` is set at the start; `follow_up_at` is set
-- once the board has decided what follows (`follow_up` is the reason shown in the request, and
-- `follow_up_task` the card that was started, if any).
ALTER TABLE board_runs ADD COLUMN implement INTEGER NOT NULL DEFAULT 0;
ALTER TABLE board_runs ADD COLUMN follow_up_at INTEGER;
ALTER TABLE board_runs ADD COLUMN follow_up TEXT NOT NULL DEFAULT '';
ALTER TABLE board_runs ADD COLUMN follow_up_task INTEGER;
