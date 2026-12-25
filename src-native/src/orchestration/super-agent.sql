CREATE TABLE workspace_policies (
    workspace TEXT PRIMARY KEY,
    autonomy TEXT NOT NULL DEFAULT 'balanced' CHECK (autonomy IN ('manual', 'balanced', 'trustedLocal')),
    allow_shell_checks INTEGER NOT NULL DEFAULT 1 CHECK (allow_shell_checks IN (0, 1)),
    updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
);

CREATE TABLE mandates (
    id INTEGER PRIMARY KEY,
    granted_by TEXT NOT NULL,
    reason TEXT NOT NULL,
    access_mode TEXT NOT NULL CHECK (access_mode IN ('readOnly', 'isolatedEdit')),
    allowed_paths TEXT NOT NULL DEFAULT '[]',
    allow_shell INTEGER NOT NULL DEFAULT 0 CHECK (allow_shell IN (0, 1)),
    max_steps INTEGER NOT NULL DEFAULT 32,
    max_duration_secs INTEGER NOT NULL DEFAULT 900,
    max_revisions INTEGER NOT NULL DEFAULT 2,
    can_publish INTEGER NOT NULL DEFAULT 0 CHECK (can_publish IN (0, 1)),
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
);

CREATE TABLE sources (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('desktopChat', 'localGit', 'githubPoll')),
    workspace TEXT NOT NULL,
    name TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    config TEXT NOT NULL DEFAULT '{}',
    cursor TEXT NOT NULL DEFAULT '',
    last_polled_at INTEGER,
    last_error TEXT,
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
);
CREATE INDEX sources_by_workspace ON sources (workspace, id);

CREATE TABLE threads (
    id TEXT PRIMARY KEY,
    source_kind TEXT NOT NULL,
    workspace TEXT NOT NULL,
    title TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
);
CREATE INDEX threads_by_workspace ON threads (workspace, created_at DESC);

DROP TRIGGER IF EXISTS task_status_changed;

CREATE TABLE tasks_v6 (
    id INTEGER PRIMARY KEY,
    run_id INTEGER NOT NULL REFERENCES runs(id),
    input TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN (
        'draft',
        'awaitingApproval',
        'queued',
        'running',
        'cancelling',
        'awaitingAnswer',
        'watchdogPaused',
        'verifying',
        'awaitingReview',
        'succeeded',
        'failed',
        'cancelled',
        'interrupted'
    )),
    attempt INTEGER NOT NULL DEFAULT 0,
    queued_at INTEGER,
    input_cursor INTEGER NOT NULL DEFAULT 0,
    local_test INTEGER NOT NULL DEFAULT 0 CHECK (local_test IN (0, 1)),
    mandate_id INTEGER REFERENCES mandates(id),
    source_kind TEXT NOT NULL DEFAULT 'desktopChat',
    thread_id TEXT,
    progress TEXT,
    watchdog_nudges INTEGER NOT NULL DEFAULT 0,
    applied_ref TEXT,
    CHECK ((status = 'queued') = (queued_at IS NOT NULL))
);

INSERT INTO tasks_v6 (
    id, run_id, input, status, attempt, queued_at, input_cursor, local_test
)
SELECT
    id, run_id, input, status, attempt, queued_at, input_cursor, local_test
FROM tasks;

DROP TABLE tasks;
ALTER TABLE tasks_v6 RENAME TO tasks;

CREATE INDEX tasks_by_run ON tasks (run_id, id);
CREATE INDEX tasks_by_queue ON tasks (queued_at, id) WHERE status = 'queued';
CREATE INDEX tasks_by_attention ON tasks (status, id)
    WHERE status IN ('draft', 'awaitingApproval', 'awaitingAnswer', 'watchdogPaused', 'awaitingReview', 'failed', 'interrupted');

CREATE TRIGGER task_status_changed AFTER UPDATE OF status ON tasks
BEGIN
    UPDATE runs SET revision = revision + 1 WHERE id = NEW.run_id;
END;

CREATE TABLE triggers (
    id INTEGER PRIMARY KEY,
    source_id INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    external_id TEXT NOT NULL,
    thread_key TEXT NOT NULL,
    author TEXT NOT NULL,
    authorized INTEGER NOT NULL DEFAULT 0 CHECK (authorized IN (0, 1)),
    payload TEXT NOT NULL,
    decision TEXT NOT NULL DEFAULT 'pending' CHECK (decision IN ('pending', 'ignored', 'routed', 'ticketed')),
    ticket_id INTEGER REFERENCES tasks(id),
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
    UNIQUE (source_id, external_id)
);

CREATE TABLE subscriptions (
    id INTEGER PRIMARY KEY,
    thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
    UNIQUE (thread_id, task_id)
);
CREATE INDEX subscriptions_by_thread ON subscriptions (thread_id, active, id);

CREATE TABLE ticket_events (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    attempt INTEGER NOT NULL DEFAULT 0,
    kind TEXT NOT NULL,
    summary TEXT NOT NULL,
    detail TEXT,
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
);
CREATE INDEX ticket_events_by_task ON ticket_events (task_id, id);

CREATE TABLE outbox_effects (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('chatDelivery', 'memoryDistill', 'sourceReply', 'notification')),
    dedupe_key TEXT NOT NULL UNIQUE,
    payload TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'processing', 'done', 'failed')),
    attempts INTEGER NOT NULL DEFAULT 0,
    next_attempt_at INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
    completed_at INTEGER
);
CREATE INDEX outbox_pending ON outbox_effects (status, next_attempt_at, id)
    WHERE status IN ('pending', 'failed');

PRAGMA user_version = 6;
