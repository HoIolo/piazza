CREATE TABLE agent_chats (
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    title TEXT NOT NULL
);
CREATE TABLE agent_turns (
    id INTEGER PRIMARY KEY,
    chat_id TEXT NOT NULL REFERENCES agent_chats(id),
    request_id TEXT NOT NULL,
    message TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('planning', 'ready', 'failed')),
    reply TEXT,
    run_id INTEGER REFERENCES runs(id),
    error TEXT,
    UNIQUE (chat_id, request_id)
);
CREATE INDEX agent_chats_by_workspace ON agent_chats (workspace);
CREATE INDEX agent_turns_by_chat ON agent_turns (chat_id, id);
CREATE UNIQUE INDEX agent_turns_planning ON agent_turns (chat_id) WHERE state = 'planning';
CREATE INDEX runs_by_workspace ON runs (workspace, id);
PRAGMA user_version = 2;
