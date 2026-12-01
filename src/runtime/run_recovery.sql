-- The ledger of automatic recovery: how often the board has already retried the run of an owner
-- (a card now; a request or an epic can own a run too) for each kind of stop, so that the
-- attempts stay within their bounds. A row is dropped when the owner shows progress, and a row
-- older than the recovery window no longer counts.
CREATE TABLE board_recovery (
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    -- `RunOwner::key`: `card:<id>` or `request:<id>`.
    owner TEXT NOT NULL CHECK (trim(owner) <> ''),
    -- The kind of stop: a run reason (`failed`, `stalled`, `denied`, `ended_unmet`), `switch`
    -- for the changes of agent, or `raised` once a question has been raised for the owner.
    kind TEXT NOT NULL CHECK (trim(kind) <> ''),
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    first_at INTEGER NOT NULL,
    last_at INTEGER NOT NULL,
    -- What the owner had achieved at the last attempt (acceptance conditions met plus results);
    -- more of it later is progress.
    progress INTEGER NOT NULL DEFAULT 0,
    -- The agents the owner was taken away from, as IDs separated by spaces; a switch never
    -- goes back to one of them until progress is made.
    left_agents TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (project_id, owner, kind)
) STRICT;
