-- The dispatched work items whose session waits for a person's answer. The server sweep
-- rewrites it; a waiting execution session does not use an execution slot.
CREATE TABLE IF NOT EXISTS scheduler_waiting (
    work_id INTEGER PRIMARY KEY
) STRICT;

-- A read-only planning session shares its workspace with other sessions, so the path of a
-- reservation is no longer unique; the scheduler decides which reservations conflict.
CREATE TABLE scheduler_workspaces_shared (
    work_id INTEGER PRIMARY KEY REFERENCES work_items(id),
    path TEXT NOT NULL,
    fingerprint TEXT NOT NULL
) STRICT;
INSERT INTO scheduler_workspaces_shared SELECT work_id, path, fingerprint FROM scheduler_workspaces;
DROP TABLE scheduler_workspaces;
ALTER TABLE scheduler_workspaces_shared RENAME TO scheduler_workspaces;
