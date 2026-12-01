-- When a board run's provider process started and when its state last changed, so a card's run
-- state can say how long it has been in it. The triggers keep both current from the scheduler's
-- own writes; nothing else writes them.
ALTER TABLE board_runs ADD COLUMN started_at INTEGER;
ALTER TABLE board_runs ADD COLUMN state_changed_at INTEGER;

CREATE TRIGGER board_runs_started AFTER UPDATE OF state ON scheduler_dispatches
WHEN NEW.state = 'running' AND OLD.state != 'running'
BEGIN
    UPDATE board_runs
    SET started_at = COALESCE(started_at, CAST(strftime('%s', 'now') AS INTEGER)),
        state_changed_at = CAST(strftime('%s', 'now') AS INTEGER)
    WHERE work_id = NEW.work_id;
END;

CREATE TRIGGER board_runs_released AFTER UPDATE OF state ON scheduler_dispatches
WHEN NEW.state = 'released' AND OLD.state != 'released'
BEGIN
    UPDATE board_runs SET state_changed_at = CAST(strftime('%s', 'now') AS INTEGER)
    WHERE work_id = NEW.work_id;
END;

CREATE TRIGGER board_runs_marked AFTER UPDATE OF stopped_at, ended_at ON board_runs
BEGIN
    UPDATE board_runs SET state_changed_at = CAST(strftime('%s', 'now') AS INTEGER)
    WHERE work_id = NEW.work_id;
END;

CREATE TRIGGER board_runs_waiting AFTER UPDATE OF waiting_reason ON scheduler_work
BEGIN
    UPDATE board_runs SET state_changed_at = CAST(strftime('%s', 'now') AS INTEGER)
    WHERE work_id = NEW.work_id;
END;
