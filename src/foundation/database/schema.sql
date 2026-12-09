-- The one schema of `agboard.db`. A new database is created from it in one step and stamped
-- with `SCHEMA_VERSION` (`foundation/database/mod.rs`); a database at any other version is refused.
-- Change the schema here and raise the version; there are no migrations.

-- Work and execution ---------------------------------------------------------------------------

CREATE TABLE work_items (
    id INTEGER PRIMARY KEY,
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    workspace TEXT NOT NULL CHECK (workspace <> ''),
    kind TEXT NOT NULL CHECK (kind IN ('epic', 'task')),
    parent_epic_id INTEGER,
    title TEXT NOT NULL CHECK (trim(title) <> ''),
    rank INTEGER NOT NULL,
    lane TEXT NOT NULL DEFAULT 'backlog',
    phase TEXT NOT NULL DEFAULT 'requested',
    version INTEGER NOT NULL DEFAULT 1 CHECK (version > 0),
    current_revision_id INTEGER REFERENCES plan_revisions (id),
    current_contract_id INTEGER REFERENCES execution_contracts (id),
    UNIQUE (id, project_id, workspace),
    FOREIGN KEY (parent_epic_id, project_id, workspace)
        REFERENCES work_items (id, project_id, workspace),
    CHECK (parent_epic_id IS NULL OR kind = 'task'),
    CHECK (
        (lane = 'backlog' AND phase IN ('requested', 'planning', 'awaiting_approval')) OR
        (lane = 'todo' AND phase = 'ready') OR
        (lane = 'doing' AND phase IN ('ready', 'executing', 'revising', 'verifying')) OR
        (lane = 'done' AND phase = 'completed') OR
        (lane = 'canceled' AND phase = 'canceled')
    )
);
CREATE INDEX work_items_board_order ON work_items (project_id, rank, id);
CREATE INDEX work_items_epic_children ON work_items (parent_epic_id, rank, id);
CREATE TRIGGER work_items_parent_must_be_epic BEFORE INSERT ON work_items
WHEN NEW.parent_epic_id IS NOT NULL
    AND NOT EXISTS (SELECT 1 FROM work_items WHERE id = NEW.parent_epic_id AND kind = 'epic')
BEGIN
    SELECT RAISE(ABORT, 'parent must be an epic');
END;

CREATE TABLE sessions (
    id INTEGER PRIMARY KEY,
    work_id INTEGER NOT NULL REFERENCES work_items (id),
    phase TEXT NOT NULL CHECK (phase IN ('planning', 'execution')),
    provider TEXT NOT NULL CHECK (trim(provider) <> ''),
    native_id TEXT
);
CREATE INDEX sessions_by_work ON sessions (work_id, id);

CREATE TABLE attempts (
    id INTEGER PRIMARY KEY,
    session_id INTEGER NOT NULL REFERENCES sessions (id),
    epoch INTEGER NOT NULL CHECK (epoch > 0),
    state TEXT NOT NULL CHECK (state IN (
        'queued', 'starting', 'running', 'stopping', 'suspended',
        'retry_wait', 'finished', 'failed', 'unknown'
    )),
    owner_token TEXT NOT NULL CHECK (trim(owner_token) <> ''),
    contract_id INTEGER REFERENCES execution_contracts (id),
    UNIQUE (session_id, epoch)
);

-- The usage of an attempt as the provider reported it over ACP (see `runs::usage`): the tokens
-- of its turns added up, and the cost the provider gave for the session, when it gave one. An
-- attempt that reported nothing has no row. `input_tokens` excludes the cache reads and writes;
-- `thought_tokens` is the thinking part of `output_tokens`.
CREATE TABLE attempt_usage (
    attempt_id INTEGER PRIMARY KEY REFERENCES attempts (id) ON DELETE CASCADE,
    input_tokens INTEGER NOT NULL DEFAULT 0 CHECK (input_tokens >= 0),
    output_tokens INTEGER NOT NULL DEFAULT 0 CHECK (output_tokens >= 0),
    cache_read_tokens INTEGER NOT NULL DEFAULT 0 CHECK (cache_read_tokens >= 0),
    cache_write_tokens INTEGER NOT NULL DEFAULT 0 CHECK (cache_write_tokens >= 0),
    thought_tokens INTEGER NOT NULL DEFAULT 0 CHECK (thought_tokens >= 0),
    cost_amount REAL CHECK (cost_amount IS NULL OR cost_amount >= 0),
    cost_currency TEXT CHECK (cost_currency IS NULL OR trim(cost_currency) <> ''),
    updated_at INTEGER NOT NULL,
    CHECK ((cost_amount IS NULL) = (cost_currency IS NULL))
) STRICT;

-- Documents and contracts ----------------------------------------------------------------------

CREATE TABLE work_documents (
    work_id INTEGER NOT NULL REFERENCES work_items (id),
    hash TEXT NOT NULL CHECK (length(hash) = 64 AND hash NOT GLOB '*[^0-9a-f]*'),
    PRIMARY KEY (work_id, hash)
);
CREATE INDEX work_documents_by_hash ON work_documents (hash);

CREATE TABLE plan_revisions (
    id INTEGER PRIMARY KEY,
    work_id INTEGER NOT NULL REFERENCES work_items (id),
    revision_number INTEGER NOT NULL CHECK (revision_number > 0),
    document_hash TEXT NOT NULL,
    summary TEXT NOT NULL CHECK (trim(summary) <> ''),
    UNIQUE (work_id, revision_number),
    FOREIGN KEY (work_id, document_hash) REFERENCES work_documents (work_id, hash)
);

CREATE TABLE execution_contracts (
    id INTEGER PRIMARY KEY,
    work_id INTEGER NOT NULL REFERENCES work_items (id),
    kind TEXT NOT NULL CHECK (kind IN ('plan_approval', 'direct_execution')),
    revision_id INTEGER REFERENCES plan_revisions (id),
    document_hash TEXT NOT NULL,
    authorized_by TEXT NOT NULL CHECK (trim(authorized_by) <> ''),
    authorized_at INTEGER NOT NULL,
    CHECK (
        (kind = 'plan_approval' AND revision_id IS NOT NULL) OR
        (kind = 'direct_execution' AND revision_id IS NULL)
    ),
    FOREIGN KEY (work_id, document_hash) REFERENCES work_documents (work_id, hash)
);
CREATE INDEX execution_contracts_by_work ON execution_contracts (work_id, id);

CREATE TRIGGER plan_revisions_immutable_update BEFORE UPDATE ON plan_revisions
BEGIN
    SELECT RAISE(ABORT, 'plan revisions are immutable');
END;
CREATE TRIGGER plan_revisions_immutable_delete BEFORE DELETE ON plan_revisions
BEGIN
    SELECT RAISE(ABORT, 'plan revisions cannot be deleted');
END;
CREATE TRIGGER execution_contracts_immutable_update BEFORE UPDATE ON execution_contracts
BEGIN
    SELECT RAISE(ABORT, 'execution contracts are immutable');
END;
CREATE TRIGGER execution_contracts_immutable_delete BEFORE DELETE ON execution_contracts
BEGIN
    SELECT RAISE(ABORT, 'execution contracts cannot be deleted');
END;

-- Scheduler ------------------------------------------------------------------------------------

-- `provider` is a built-in provider or `external:<id>` for one the user registered in
-- provider registry. `agent_id` is the agent of a run that has no card (an epic's run or a
-- request's planning run), and of a card's run that runs as another agent than the card's (a
-- hand-over to recover it). A card's run of the card's own agent keeps none here: its agent is
-- read from the card file when the run starts (see `scheduler_dispatches.agent_id`).
CREATE TABLE scheduler_work (
    work_id INTEGER PRIMARY KEY REFERENCES work_items(id) ON DELETE CASCADE,
    provider TEXT NOT NULL CHECK (trim(provider) <> ''),
    agent_id TEXT,
    planning_authorized INTEGER NOT NULL DEFAULT 0 CHECK (planning_authorized IN (0, 1)),
    waiting_reason TEXT,
    retry_at INTEGER,
    retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0)
) STRICT;

-- A workspace remains reserved by its work while an execution safely waits for input, even
-- though the paused attempt does not use a session slot. A read-only planning session shares
-- its workspace with other sessions, so the path is not unique; the scheduler decides which
-- reservations conflict.
CREATE TABLE scheduler_workspaces (
    work_id INTEGER PRIMARY KEY REFERENCES work_items(id),
    path TEXT NOT NULL,
    fingerprint TEXT NOT NULL
) STRICT;

-- A reservation is committed before any agent can start. Starting is a separate durable step so
-- recovery can distinguish an unused reservation from an attempt for which a child process may
-- already exist. `agent_id` is the agent the attempt runs as, fixed when it is reserved: the
-- card's agent for a card's run, `scheduler_work.agent_id` for a run without a card. It is what
-- an attempt holds a slot of, and which agent a saved session belongs to.
CREATE TABLE scheduler_dispatches (
    attempt_id INTEGER PRIMARY KEY REFERENCES attempts(id),
    work_id INTEGER NOT NULL REFERENCES work_items(id),
    agent_id TEXT,
    state TEXT NOT NULL CHECK (state IN ('reserved', 'starting', 'running', 'stopping', 'unknown', 'released')),
    pid INTEGER CHECK (pid IS NULL OR pid > 0),
    process_fingerprint TEXT,
    CHECK ((pid IS NULL) = (process_fingerprint IS NULL))
) STRICT;
CREATE UNIQUE INDEX scheduler_dispatches_active_work
    ON scheduler_dispatches(work_id) WHERE state != 'released';

CREATE TABLE scheduler_provider_wait (
    provider TEXT PRIMARY KEY CHECK (trim(provider) <> ''),
    retry_at INTEGER NOT NULL
) STRICT;

-- The dispatched work items whose session waits for a person's answer. The server sweep rewrites
-- it; a waiting execution session does not use an execution slot.
CREATE TABLE scheduler_waiting (
    work_id INTEGER PRIMARY KEY
) STRICT;

-- Board runs -----------------------------------------------------------------------------------

-- Links a work item started from the board to what started it, and keeps how its run ended.
-- A run started from a card names that card (`task_id`); an epic's run names its `run_key`
-- (see `epic_runs`). A planning run started from a request that has no card names the request
-- (`request_id`). A row has exactly one of the two.
CREATE TABLE board_runs (
    work_id INTEGER PRIMARY KEY REFERENCES work_items(id) ON DELETE CASCADE,
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    task_id INTEGER,
    request_id TEXT CHECK (request_id IS NULL OR trim(request_id) <> ''),
    -- The first instruction of a request's planning run; empty for a card's run.
    brief TEXT NOT NULL DEFAULT '',
    -- What the board held when the run was linked (opaque to the store), so the run's own
    -- epics and tasks can be told from the ones that existed before; empty for a card's run.
    baseline TEXT NOT NULL DEFAULT '',
    linked_at INTEGER NOT NULL DEFAULT (CAST(strftime('%s', 'now') AS INTEGER)),
    ended_at INTEGER,
    exit_code INTEGER,
    denied_tools TEXT NOT NULL DEFAULT '',
    -- When a person asked to stop the run, so that its end is a stop and not a failure to retry.
    stopped_at INTEGER,
    -- A planning run that also carries a small request through to implementation: when it ends
    -- well the board starts the one card it made. `implement` is set at the start; `follow_up_at`
    -- is set once the board has decided what follows (`follow_up` is the reason shown in the
    -- request, and `follow_up_task` the card that was started, if any).
    implement INTEGER NOT NULL DEFAULT 0,
    follow_up_at INTEGER,
    follow_up TEXT NOT NULL DEFAULT '',
    follow_up_task INTEGER,
    -- When a run that resumed a saved session failed before the provider reported the session:
    -- the session could not be resumed, so the next run of the card starts a new one.
    resume_failed_at INTEGER,
    -- When the provider process started and when the run's state last changed, so a card's run
    -- state can say how long it has been in it. The triggers below keep both current from the
    -- scheduler's own writes; nothing else writes them.
    started_at INTEGER,
    state_changed_at INTEGER,
    -- What a run that resumes a saved session says if the resume fails: the work of the earlier
    -- runs, which the new session the retry opens starts with. Empty for a run that does not
    -- resume.
    resume_fallback TEXT NOT NULL DEFAULT '',
    -- 1 for the run of a card of a planned epic that a person explicitly had started alone,
    -- outside the epic's run (`orchestrate run --force`), and for every later run of the card
    -- that continues it (a resume, a note, or a recovery). The exception belongs to the runs,
    -- never to the card.
    forced INTEGER NOT NULL DEFAULT 0 CHECK (forced IN (0, 1)),
    CHECK ((task_id IS NULL) <> (request_id IS NULL))
) STRICT;
CREATE INDEX board_runs_by_task ON board_runs (project_id, task_id, work_id);
-- A request's planning run can be resumed, or started again with the earlier runs' log, so a
-- request owns more than one run, one after the other.
CREATE INDEX board_runs_by_request ON board_runs (project_id, request_id, work_id)
    WHERE request_id IS NOT NULL;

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

-- The run of an epic belongs to the epic, not to the last card it has to do. `run_key` is the
-- number the epic's run goes by in the tables that key a run by a card number (`board_runs`,
-- `board_worktrees`): a negative number no card has, given once and never reused, so the run,
-- its worktree, and its logs outlive every card of the epic.
CREATE TABLE epic_runs (
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    epic_id TEXT NOT NULL CHECK (trim(epic_id) <> ''),
    run_key INTEGER NOT NULL UNIQUE CHECK (run_key < 0),
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (project_id, epic_id)
) STRICT;

-- The ledger of automatic recovery: how often the board has already retried the run of an owner
-- for each kind of stop, so that the attempts stay within their bounds. A row is dropped when the
-- owner shows progress, and a row older than the recovery window no longer counts.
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
    -- The question the board raised when automatic recovery gave up on the owner, so that the
    -- answer can be traced back to the run it is about. Only the row of kind `raised` holds one.
    question_id TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (project_id, owner, kind)
) STRICT;

-- Worktrees ------------------------------------------------------------------------------------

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
    -- The last setup command's exit code and output.
    setup_exit INTEGER,
    setup_log TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (project_id, task_id)
) STRICT;

-- One row. `max_worktrees` is NULL for the default: no limit.
CREATE TABLE board_worktree_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    max_worktrees INTEGER CHECK (max_worktrees IS NULL OR max_worktrees > 0)
) STRICT;
INSERT INTO board_worktree_settings (id) VALUES (1);

-- Per project: a command run once in each new worktree, and the ignored folders (such as
-- `node_modules`) copied into it from the project's folder, one relative path per line.
-- `seed_paths` only counts when a person set it (`seed_explicit`): otherwise the well-known
-- dependency folders that git ignores are seeded automatically. An explicit empty list seeds
-- nothing.
CREATE TABLE board_worktree_projects (
    project_id TEXT PRIMARY KEY CHECK (trim(project_id) <> ''),
    setup_command TEXT NOT NULL DEFAULT '',
    setup_timeout_seconds INTEGER NOT NULL DEFAULT 600 CHECK (setup_timeout_seconds > 0),
    seed_paths TEXT NOT NULL DEFAULT '',
    seed_explicit INTEGER NOT NULL DEFAULT 0
) STRICT;

-- Board state ------------------------------------------------------------------------------------

-- Per project: a counter every board write transaction bumps, so a reader can tell that the board
-- changed.
CREATE TABLE board_revisions (
    project_id TEXT PRIMARY KEY CHECK (trim(project_id) <> ''),
    revision INTEGER NOT NULL DEFAULT 0 CHECK (revision >= 0)
) STRICT;

-- File write intents. A transaction that also changes a document (`TASK.md`, `EPIC.md`) records
-- the new bytes here; after COMMIT the file is replaced and the row is deleted. Recovery rolls a
-- pending row forward. `path` is relative to the data area's `shared/` folder, with `/`
-- separators. `old_digest` is the hex SHA-256 the file must have on disk before the write
-- (NULL: the file must not exist). `new_digest` and `new_bytes` are both NULL for a delete.
CREATE TABLE board_file_writes (
    id INTEGER PRIMARY KEY,
    project_id TEXT NOT NULL CHECK (trim(project_id) <> ''),
    path TEXT NOT NULL CHECK (path <> ''),
    old_digest TEXT,
    new_digest TEXT,
    new_bytes BLOB,
    created_at TEXT NOT NULL,
    UNIQUE (path),
    CHECK ((new_digest IS NULL) = (new_bytes IS NULL))
) STRICT;

-- One row per project. The project's files live in `shared/projects/<id>/`; a folder without a
-- row, or a row without a folder, is not a project. `created_at` is UTC, second precision.
CREATE TABLE board_projects (
    id TEXT PRIMARY KEY CHECK (length(id) = 32),
    name TEXT NOT NULL UNIQUE CHECK (trim(name) <> ''),
    created_at TEXT NOT NULL,
    next_task_id INTEGER NOT NULL CHECK (next_task_id >= 1),
    next_question_id INTEGER NOT NULL DEFAULT 1 CHECK (next_question_id >= 1),
    default_epics_seeded INTEGER NOT NULL DEFAULT 0 CHECK (default_epics_seeded IN (0, 1)),
    release_version TEXT
) STRICT;

-- One row per task: what `task.json` held, as one JSON document in `doc`, checked by the
-- reader like the file was. The task's body, conditions, and history stay in `TASK.md`.
CREATE TABLE board_tasks (
    project_id TEXT NOT NULL CHECK (length(project_id) = 32),
    id INTEGER NOT NULL CHECK (id > 0),
    doc TEXT NOT NULL,
    PRIMARY KEY (project_id, id)
) STRICT;

-- One row per epic: what `epic.json` held, as one JSON document in `doc`. The epic's document
-- stays in `EPIC.md`.
CREATE TABLE board_epics (
    project_id TEXT NOT NULL CHECK (length(project_id) = 32),
    id TEXT NOT NULL CHECK (id <> ''),
    doc TEXT NOT NULL,
    PRIMARY KEY (project_id, id)
) STRICT;

-- One row per message: what `qa/Q-<n>/QA.md` held, the same Markdown text, in `doc`. The
-- message's images stay in `qa/Q-<n>/attachments/`.
CREATE TABLE board_messages (
    project_id TEXT NOT NULL CHECK (length(project_id) = 32),
    id TEXT NOT NULL CHECK (id GLOB 'Q-[1-9]*'),
    doc TEXT NOT NULL,
    PRIMARY KEY (project_id, id)
) STRICT;

-- One row per document of a whole project, in `doc` as the file held it: `agents` (what
-- `agents.json` held), `connections` (what `.internal/connections.json` held), and `set_aside`
-- (what `notify/messages-set-aside.json` held).
CREATE TABLE board_project_docs (
    project_id TEXT NOT NULL CHECK (length(project_id) = 32),
    id TEXT NOT NULL CHECK (id IN ('agents', 'connections', 'set_aside')),
    doc TEXT NOT NULL,
    PRIMARY KEY (project_id, id)
) STRICT;

-- One row per periodic summary of a project, its JSON in `doc`, as one line of the old
-- `notify/YYYY-MM-DD.ldjson` held it. A write moves the revision `<project>/notify` in
-- `board_revisions`, which the server announces as a change of the summaries.
CREATE TABLE board_summaries (
    project_id TEXT NOT NULL CHECK (length(project_id) = 32),
    id TEXT NOT NULL CHECK (id <> ''),
    doc TEXT NOT NULL,
    PRIMARY KEY (project_id, id)
) STRICT;

-- The app-level settings, one row each, its JSON in `doc` as the old file held it:
-- `preferences` (display preferences), `notification_settings` (phone notifications),
-- `monitor_connection` (remote-access connection), `modes` (agent modes), and `onboarding`
-- (the guided tour a person has seen); and for remote access, `remote_devices` (the registered
-- phones, with token digests only), `push_subscriptions` (their Web Push subscriptions),
-- `push_ledger` (what was sent to which device), and `vapid_key` (the board's Web Push key); and
-- `bindings` (which local folder works on which project) and `providers` (the external ACP
-- providers registered with `agboard provider`, the JSON array as written).
CREATE TABLE app_documents (
    id TEXT PRIMARY KEY CHECK (id IN ('preferences', 'notification_settings', 'monitor_connection', 'modes', 'onboarding', 'remote_devices', 'push_subscriptions', 'push_ledger', 'vapid_key', 'bindings', 'providers')),
    doc TEXT NOT NULL
) STRICT;

-- What the agent hook delivered earlier in each agent session (`src/agent/hook_state.rs`): the
-- JSON state in `doc`, keyed by the session, with `seen_at` (Unix seconds) so that the rows of
-- sessions that never reported their end are pruned.
CREATE TABLE app_hook_sessions (
    key TEXT PRIMARY KEY CHECK (key <> ''),
    doc TEXT NOT NULL,
    seen_at INTEGER NOT NULL
) STRICT;

-- The write leases (`src/foundation/database/lease.rs`): one row per key while an operation reads,
-- checks, and saves it. `project/<id>` is a project's lease and `bindings` the folder bindings'.
-- `owner` tells the holder's lease apart; `pid` and `fingerprint` tell whether its process is gone.
CREATE TABLE app_write_leases (
    key TEXT PRIMARY KEY CHECK (key <> ''),
    owner TEXT NOT NULL,
    pid INTEGER NOT NULL,
    fingerprint TEXT NOT NULL,
    acquired_at INTEGER NOT NULL
) STRICT;
