use std::fs::{self, File, OpenOptions};
use std::path::Path;

use rusqlite::{params, types::Type, Connection, Error, OptionalExtension, Row, Transaction};
use serde::{de::DeserializeOwned, Serialize};

use super::model::{Draft, RunSnapshot, TaskSnapshot};
use super::origin::Origin;

pub(super) struct Store {
    pub(super) db: Connection,
    _lock: File,
}

impl Store {
    pub(super) fn open(root: &Path) -> Result<Self, String> {
        fs::create_dir_all(root).map_err(|error| error.to_string())?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("host.lock"))
            .map_err(|error| error.to_string())?;
        fs2::FileExt::try_lock_exclusive(&lock)
            .map_err(|error| format!("无法独占编排数据目录：{error}"))?;
        let db = Connection::open(root.join("tasks.sqlite3")).map_err(|error| error.to_string())?;
        let mut store = Self { db, _lock: lock };
        store.initialize().map_err(|error| error.to_string())?;
        Ok(store)
    }

    fn initialize(&mut self) -> rusqlite::Result<()> {
        self.db
            .execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = FULL;")?;
        let version: i64 = self
            .db
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let migrations = [
            include_str!("schema.sql"),
            include_str!("chat.sql"),
            include_str!("chat-delivery.sql"),
            include_str!("task-inputs.sql"),
            include_str!("local-test.sql"),
        ];
        let upgrades = usize::try_from(version)
            .ok()
            .and_then(|version| migrations.get(version..))
            .ok_or_else(|| {
                rusqlite::Error::InvalidParameterName(format!("不支持的编排数据库版本 {version}"))
            })?;
        if !upgrades.is_empty() {
            let transaction = self.db.transaction()?;
            for migration in upgrades {
                transaction.execute_batch(migration)?;
            }
            transaction.commit()?;
        }
        self.db.execute(
            "UPDATE agent_turns SET state = 'failed', error = '应用已重启，请重新发送这条消息。'
             WHERE state = 'planning'",
            [],
        )?;
        self.db.execute(
            "UPDATE agent_turns SET delivery_revision = NULL WHERE delivery IS NULL AND delivery_revision IS NOT NULL",
            [],
        )?;
        self.recover_interrupted()
    }

    pub(super) fn create(&mut self, draft: Draft) -> Result<RunSnapshot, String> {
        let transaction = self.db.transaction().map_err(|error| error.to_string())?;
        let (id, created) =
            Self::insert_draft(&transaction, &draft).map_err(|error| error.to_string())?;
        transaction.commit().map_err(|error| error.to_string())?;
        let run = self.read(id).map_err(|error| error.to_string())?;
        if !created && !matches_draft(&run, &draft) {
            return Err("该请求 ID 已用于不同的计划".into());
        }
        Ok(run)
    }

    pub(super) fn insert_draft(
        transaction: &Transaction<'_>,
        draft: &Draft,
    ) -> rusqlite::Result<(i64, bool)> {
        let origin = encode(&draft.origin)?;
        let existing = transaction
            .query_row(
                "SELECT id FROM runs WHERE origin = ?1 AND request_id = ?2",
                params![origin, draft.request_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = existing {
            return Ok((id, false));
        }
        transaction.execute(
            "INSERT INTO runs (origin, request_id, workspace, goal, model) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![origin, draft.request_id, draft.workspace, draft.goal, encode(&draft.model)?],
        )?;
        let id = transaction.last_insert_rowid();
        for task in &draft.tasks {
            transaction.execute(
                "INSERT INTO tasks (run_id, input) VALUES (?1, ?2)",
                params![id, encode(task)?],
            )?;
        }
        Ok((id, true))
    }

    pub(super) fn list(&self, origin: Origin) -> rusqlite::Result<Vec<i64>> {
        if let Origin::Workspace { path } = &origin {
            let mut query = self
                .db
                .prepare("SELECT id FROM runs WHERE workspace = ?1 ORDER BY id DESC")?;
            return query.query_map([path], |row| row.get(0))?.collect();
        }
        let mut query = self
            .db
            .prepare("SELECT id FROM runs WHERE origin = ?1 ORDER BY id DESC")?;
        let rows = query.query_map([encode(&origin)?], |row| row.get(0))?;
        rows.collect()
    }

    pub(super) fn list_all(&self) -> rusqlite::Result<Vec<i64>> {
        let mut query = self.db.prepare("SELECT id FROM runs ORDER BY id DESC")?;
        let rows = query.query_map([], |row| row.get(0))?;
        rows.collect()
    }

    pub(super) fn has_active_tasks(&self) -> rusqlite::Result<bool> {
        self.db.query_row(
            "SELECT EXISTS (SELECT 1 FROM tasks WHERE status IN ('queued', 'running', 'cancelling'))",
            [],
            |row| row.get(0),
        )
    }

    pub(super) fn read(&self, id: i64) -> rusqlite::Result<RunSnapshot> {
        let mut run = self.db.query_row(
            "SELECT origin, workspace, goal, model, revision FROM runs WHERE id = ?1",
            [id],
            |row| {
                Ok(RunSnapshot {
                    id,
                    revision: row.get(4)?,
                    origin: decode(row, 0)?,
                    workspace: row.get(1)?,
                    goal: row.get(2)?,
                    model: decode(row, 3)?,
                    tasks: Vec::new(),
                })
            },
        )?;
        let mut query = self.db.prepare(
            "SELECT t.id, t.input, json_quote(t.status), t.attempt, a.outcome, a.started_at, a.finished_at
             FROM tasks t
             LEFT JOIN attempts a ON a.task_id = t.id AND a.number = t.attempt
             WHERE t.run_id = ?1 ORDER BY t.id",
        )?;
        let rows = query.query_map([id], |row| {
            Ok(TaskSnapshot {
                id: row.get(0)?,
                input: decode(row, 1)?,
                status: decode(row, 2)?,
                attempt: row.get(3)?,
                started_at: row.get(5)?,
                finished_at: row.get(6)?,
                outcome: row
                    .get::<_, Option<String>>(4)?
                    .map(|value| decode_value(4, &value))
                    .transpose()?,
            })
        })?;
        run.tasks = rows.collect::<rusqlite::Result<_>>()?;
        Ok(run)
    }
}

fn matches_draft(run: &RunSnapshot, draft: &Draft) -> bool {
    run.workspace == draft.workspace
        && run.goal == draft.goal
        && run.model == draft.model
        && run.tasks.iter().map(|task| &task.input).eq(&draft.tasks)
}

pub(super) fn encode(value: &impl Serialize) -> rusqlite::Result<String> {
    serde_json::to_string(value)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
}

pub(super) fn decode<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    decode_value(index, &row.get::<_, String>(index)?)
}

fn decode_value<T: DeserializeOwned>(index: usize, value: &str) -> rusqlite::Result<T> {
    serde_json::from_str(value)
        .map_err(|error| Error::FromSqlConversionFailure(index, Type::Text, error.into()))
}
