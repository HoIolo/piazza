CREATE TABLE runs (
    id INTEGER PRIMARY KEY,
    origin TEXT NOT NULL,
    request_id TEXT NOT NULL,
    workspace TEXT NOT NULL,
    goal TEXT NOT NULL,
    model TEXT NOT NULL,
    revision INTEGER NOT NULL DEFAULT 0,
    UNIQUE (origin, request_id)
);
CREATE TABLE tasks (
    id INTEGER PRIMARY KEY,
    run_id INTEGER NOT NULL REFERENCES runs(id),
    input TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN (
        'draft', 'queued', 'running', 'cancelling', 'succeeded', 'failed', 'cancelled', 'interrupted'
    )),
    attempt INTEGER NOT NULL DEFAULT 0,
    queued_at INTEGER,
    CHECK ((status = 'queued') = (queued_at IS NOT NULL))
);
CREATE TABLE attempts (
    task_id INTEGER NOT NULL REFERENCES tasks(id),
    number INTEGER NOT NULL,
    started_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
    finished_at INTEGER,
    outcome TEXT,
    PRIMARY KEY (task_id, number)
);
CREATE INDEX tasks_by_run ON tasks (run_id, id);
CREATE INDEX tasks_by_queue ON tasks (queued_at, id) WHERE status = 'queued';
CREATE TRIGGER task_status_changed AFTER UPDATE OF status ON tasks
BEGIN
    UPDATE runs SET revision = revision + 1 WHERE id = NEW.run_id;
END;
PRAGMA user_version = 1;
