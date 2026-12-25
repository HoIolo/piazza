ALTER TABLE agent_turns ADD COLUMN reply_options TEXT NOT NULL DEFAULT '[]';
ALTER TABLE agent_turns ADD COLUMN delivery TEXT;
ALTER TABLE agent_turns ADD COLUMN delivery_revision INTEGER;
ALTER TABLE agent_turns ADD COLUMN delivery_after INTEGER;
CREATE UNIQUE INDEX agent_turns_by_run ON agent_turns (run_id) WHERE run_id IS NOT NULL;
PRAGMA user_version = 3;
