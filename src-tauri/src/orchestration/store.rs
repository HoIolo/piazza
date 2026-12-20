use std::fs::{self, File, OpenOptions};
use std::path::Path;

use rusqlite::{params, types::Type, Connection, Error, OptionalExtension, Row, Transaction};
use serde::{de::DeserializeOwned, Serialize};

use super::domain::{
    ActiveTicketSummary, MandateDraft, SourceKind, TaskProgress,
};
use super::model::{Draft, RunSnapshot, TaskSnapshot, TaskStatus};
use super::origin::Origin;
use super::subscriptions::{read_mandate_conn, record_event_conn};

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
            include_str!("super-agent.sql"),
        ];
        let upgrades = usize::try_from(version)
            .ok()
            .and_then(|version| migrations.get(version..))
            .ok_or_else(|| {
                rusqlite::Error::InvalidParameterName(format!("不支持的编排数据库版本 {version}"))
            })?;
        if !upgrades.is_empty() {
            self.db.execute_batch("PRAGMA foreign_keys = OFF;")?;
            let result = (|| -> rusqlite::Result<()> {
                let transaction = self.db.transaction()?;
                for migration in upgrades {
                    transaction.execute_batch(migration)?;
                }
                transaction.commit()
            })();
            self.db.execute_batch("PRAGMA foreign_keys = ON;")?;
            result?;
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
        self.recover_outbox()?;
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
        let policy_row: Option<(String, bool)> = transaction
            .query_row(
                "SELECT autonomy, allow_shell_checks FROM workspace_policies WHERE workspace = ?1",
                [&draft.workspace],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let policy = match policy_row {
            Some((autonomy, allow_shell_checks)) => super::domain::WorkspacePolicy {
                workspace: draft.workspace.clone(),
                autonomy: super::domain::AutonomyLevel::parse(&autonomy),
                allow_shell_checks,
            },
            None => super::domain::WorkspacePolicy::default_for(draft.workspace.clone()),
        };
        let (source_kind, thread_id, granted_by) = match &draft.origin {
            Origin::Conversation { session_id } => (
                SourceKind::DesktopChat,
                Some(session_id.clone()),
                "user_direct",
            ),
            Origin::Workspace { .. } => (SourceKind::DesktopChat, None, "user_direct"),
            Origin::Source { thread_id, .. } => (
                SourceKind::GithubPoll,
                Some(thread_id.clone()),
                "source_allowlist",
            ),
        };
        if let Some(tid) = &thread_id {
            Self::ensure_thread(transaction, tid, source_kind, &draft.workspace, &draft.goal)?;
        }
        for task in &draft.tasks {
            let profile = task
                .agent_id
                .as_deref()
                .and_then(|aid| super::profiles::resolve_profile(Some(&draft.workspace), aid));
            let mut mandate_draft = MandateDraft::for_task(
                &policy,
                &task.access,
                granted_by,
                match &profile {
                    Some(p) => format!("目标：{}（角色：@{}）", draft.goal, p.id),
                    None => format!("目标：{}", draft.goal),
                },
            );
            if let Some(p) = &profile {
                mandate_draft.allow_shell = policy.allow_shell_checks && p.allow_shell;
                mandate_draft.allowed_paths = p.allowed_paths.clone();
                mandate_draft.max_steps = p.max_steps.clamp(8, 120);
            }
            let mandate_id = Self::insert_mandate(transaction, &mandate_draft)?;
            transaction.execute(
                "INSERT INTO tasks (run_id, input, mandate_id, source_kind, thread_id)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    id,
                    encode(task)?,
                    mandate_id,
                    source_kind.as_str(),
                    thread_id
                ],
            )?;
            let task_id = transaction.last_insert_rowid();
            if let Some(tid) = &thread_id {
                Self::subscribe_thread(transaction, tid, task_id)?;
            }
            let _ = record_event_conn(
                transaction,
                task_id,
                0,
                "mandate",
                &format!(
                    "已签发授权契约（{}，步数上限 {}）",
                    match mandate_draft.access_mode {
                        super::domain::MandateAccess::ReadOnly => "只读",
                        super::domain::MandateAccess::IsolatedEdit => "隔离副本编辑",
                    },
                    mandate_draft.max_steps
                ),
                None,
            );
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
            "SELECT EXISTS (SELECT 1 FROM tasks WHERE status IN ('queued', 'running', 'cancelling', 'verifying'))",
            [],
            |row| row.get(0),
        )
    }

    pub(super) fn active_ticket_summaries(&self) -> rusqlite::Result<Vec<ActiveTicketSummary>> {
        let mut query = self.db.prepare(
            "SELECT r.id, t.id, r.workspace, r.origin, t.input, json_quote(t.status), t.progress, t.source_kind
             FROM tasks t
             JOIN runs r ON r.id = t.run_id
             WHERE t.status IN ('draft', 'awaitingApproval', 'queued', 'running', 'cancelling', 'awaitingAnswer', 'watchdogPaused', 'verifying', 'awaitingReview')
             ORDER BY t.id DESC
             LIMIT 32",
        )?;
        let rows = query.query_map([], |row| {
            let origin: Origin = decode(row, 3)?;
            let input: super::model::TaskInput = decode(row, 4)?;
            let status: TaskStatus = decode(row, 5)?;
            let progress: Option<TaskProgress> = decode_opt(row, 6)?;
            Ok(ActiveTicketSummary {
                run_id: row.get(0)?,
                task_id: row.get(1)?,
                workspace: row.get(2)?,
                chat_id: origin.chat_id().map(ToOwned::to_owned),
                title: input.title,
                status,
                access: input.access,
                step: progress.as_ref().map_or(0, |p| p.step),
                progress_summary: progress.map(|p| p.summary),
                source_kind: row.get(7)?,
            })
        })?;
        rows.collect()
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
            "SELECT t.id, t.input, json_quote(t.status), t.attempt, a.outcome, a.started_at, a.finished_at,
                    t.mandate_id, t.progress, t.source_kind, t.thread_id, t.watchdog_nudges, t.applied_ref
             FROM tasks t
             LEFT JOIN attempts a ON a.task_id = t.id AND a.number = t.attempt
             WHERE t.run_id = ?1 ORDER BY t.id",
        )?;
        let raw_rows = query
            .query_map([id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    decode(row, 1)?,
                    decode(row, 2)?,
                    row.get::<_, i64>(3)?,
                    decode_opt(row, 4)?,
                    row.get::<_, Option<i64>>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                    row.get::<_, Option<i64>>(7)?,
                    decode_opt::<TaskProgress>(row, 8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, i64>(11)?,
                    row.get::<_, Option<String>>(12)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut tasks = Vec::with_capacity(raw_rows.len());
        for (
            task_id,
            input,
            status,
            attempt,
            outcome,
            started_at,
            finished_at,
            mandate_id,
            progress,
            source_kind,
            thread_id,
            watchdog_nudges,
            applied_ref,
        ) in raw_rows
        {
            let mandate = mandate_id
                .map(|mid| read_mandate_conn(&self.db, mid))
                .transpose()?
                .flatten();
            let events = self.task_events(task_id, 16)?;
            tasks.push(TaskSnapshot {
                id: task_id,
                input,
                status,
                attempt,
                started_at,
                finished_at,
                outcome,
                mandate,
                progress,
                source_kind,
                thread_id,
                watchdog_nudges,
                applied_ref,
                events,
            });
        }
        run.tasks = tasks;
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

pub(super) fn decode_opt<T: DeserializeOwned>(
    row: &Row<'_>,
    index: usize,
) -> rusqlite::Result<Option<T>> {
    row.get::<_, Option<String>>(index)?
        .map(|value| decode_value(index, &value))
        .transpose()
}

fn decode_value<T: DeserializeOwned>(index: usize, value: &str) -> rusqlite::Result<T> {
    serde_json::from_str(value)
        .map_err(|error| Error::FromSqlConversionFailure(index, Type::Text, error.into()))
}
