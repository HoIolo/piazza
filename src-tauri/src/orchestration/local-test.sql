ALTER TABLE tasks ADD COLUMN local_test INTEGER NOT NULL DEFAULT 0 CHECK (local_test IN (0, 1));
PRAGMA user_version = 5;
