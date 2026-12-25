ALTER TABLE tasks ADD COLUMN input_cursor INTEGER NOT NULL DEFAULT 0;
ALTER TABLE agent_turns ADD COLUMN target_task_id INTEGER REFERENCES tasks(id);
CREATE TABLE task_inputs (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES tasks(id),
    turn_id INTEGER NOT NULL UNIQUE REFERENCES agent_turns(id)
);
CREATE INDEX task_inputs_by_task ON task_inputs (task_id, id);
PRAGMA user_version = 4;
