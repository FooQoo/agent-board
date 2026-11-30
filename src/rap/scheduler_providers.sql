-- The scheduler tables no longer hold a fixed list of providers: a provider the user
-- registered in providers.json is named `external:<id>`. Both tables are rebuilt without the
-- CHECK that listed the two built-in providers; every row is kept as it is.
CREATE TABLE scheduler_work_open (
    work_id INTEGER PRIMARY KEY REFERENCES work_items(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (trim(provider) <> ''),
    agent_id TEXT,
    planning_authorized INTEGER NOT NULL DEFAULT 0 CHECK (planning_authorized IN (0, 1)),
    waiting_reason TEXT,
    retry_at INTEGER,
    retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0)
) STRICT;
INSERT INTO scheduler_work_open (work_id, provider, planning_authorized, waiting_reason, retry_at, retry_count)
    SELECT work_id, provider, planning_authorized, waiting_reason, retry_at, retry_count FROM scheduler_work;
DROP TABLE scheduler_work;
ALTER TABLE scheduler_work_open RENAME TO scheduler_work;

CREATE TABLE scheduler_provider_wait_open (
    provider TEXT PRIMARY KEY CHECK (trim(provider) <> ''),
    retry_at INTEGER NOT NULL
) STRICT;
INSERT INTO scheduler_provider_wait_open (provider, retry_at)
    SELECT provider, retry_at FROM scheduler_provider_wait;
DROP TABLE scheduler_provider_wait;
ALTER TABLE scheduler_provider_wait_open RENAME TO scheduler_provider_wait;
