use rusqlite::{params, Connection, OptionalExtension};

use super::domain::AutonomyLevel;
use super::model::{Claim, Outcome, RunSnapshot, TaskInput, TaskInputMessage};
use super::origin::Origin;
use super::outbox::{enqueue_conn, MemoryDistillPayload, SourceReplyPayload};
use super::store::{decode, encode, Store};
use super::subscriptions::{read_mandate_conn, record_event_conn};

pub(super) const QUEUE_ORDER: &str = "(SELECT COALESCE(MAX(queued_at), 0) + 1 FROM tasks)";

impl Store {
    pub(super) fn recover_interrupted(&mut self) -> rusqlite::Result<()> {
        let transaction = self.db.transaction()?;
        transaction.execute(
            "UPDATE tasks SET status = 'failed', queued_at = NULL, local_test = 0 WHERE local_test = 1",
            [],
        )?;
        transaction.execute(
            "UPDATE attempts SET outcome = ?1 WHERE (task_id, number) IN
             (SELECT id, attempt FROM tasks WHERE status IN ('running', 'cancelling', 'verifying'))",
            [encode(&Outcome::Interrupted)?],
        )?;
        transaction.execute(
            "UPDATE tasks SET status = 'interrupted', progress = NULL
             WHERE status IN ('running', 'cancelling', 'verifying')",
            [],
        )?;
        transaction.commit()
    }

    pub(super) fn approve(&self, run_id: i64) -> rusqlite::Result<RunSnapshot> {
        Self::queue_draft(&self.db, run_id)?;
        self.read(run_id)
    }

    pub(super) fn queue_draft(connection: &Connection, run_id: i64) -> rusqlite::Result<()> {
        connection.execute(
            &format!(
                "UPDATE tasks SET status = 'queued', queued_at = {QUEUE_ORDER}
                      WHERE run_id = ?1 AND status IN ('draft', 'awaitingApproval')"
            ),
            [run_id],
        )?;
        Ok(())
    }

    pub(super) fn queue_draft_by_policy(
        connection: &Connection,
        run_id: i64,
        autonomy: AutonomyLevel,
    ) -> rusqlite::Result<()> {
        if autonomy != AutonomyLevel::Manual {
            return Self::queue_draft(connection, run_id);
        }
        let mut query = connection
            .prepare("SELECT id, input FROM tasks WHERE run_id = ?1 AND status = 'draft'")?;
        let tasks = query
            .query_map([run_id], |row| {
                Ok((row.get::<_, i64>(0)?, decode::<TaskInput>(row, 1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(query);
        for (task_id, input) in tasks {
            if matches!(input.access, super::model::TaskAccess::ReadOnly) {
                connection.execute(
                    &format!(
                        "UPDATE tasks SET status = 'queued', queued_at = {QUEUE_ORDER} WHERE id = ?1"
                    ),
                    [task_id],
                )?;
            } else {
                connection.execute(
                    "UPDATE tasks SET status = 'awaitingApproval' WHERE id = ?1",
                    [task_id],
                )?;
                let _ = enqueue_conn(
                    connection,
                    "notification",
                    &format!("attention:approval:{task_id}"),
                    &serde_json::json!({ "kind": "awaitingApproval", "taskId": task_id, "runId": run_id }),
                );
            }
        }
        Ok(())
    }

    pub(super) fn retry(
        &self,
        run_id: i64,
        task_id: i64,
        attempt: i64,
    ) -> rusqlite::Result<RunSnapshot> {
        self.db.execute(
            &format!("UPDATE tasks SET status = 'queued', queued_at = {QUEUE_ORDER}, progress = NULL, watchdog_nudges = 0
                      WHERE run_id = ?1 AND id = ?2 AND attempt = ?3
                        AND status IN ('failed', 'interrupted', 'watchdogPaused', 'cancelled')"),
            params![run_id, task_id, attempt],
        )?;
        self.read_task_run(run_id, task_id)
    }

    pub(super) fn cancel(&self, run_id: i64, task_id: i64) -> rusqlite::Result<RunSnapshot> {
        self.db.execute(
            "UPDATE tasks SET status = CASE
                 WHEN status IN ('running', 'verifying') THEN 'cancelling'
                 WHEN local_test = 1 THEN 'failed'
                 ELSE 'cancelled' END,
                 local_test = CASE WHEN status IN ('running', 'verifying') THEN local_test ELSE 0 END,
                 queued_at = NULL,
                 progress = NULL
             WHERE run_id = ?1 AND id = ?2
               AND status IN ('draft', 'awaitingApproval', 'queued', 'running', 'verifying', 'awaitingAnswer', 'watchdogPaused')",
            params![run_id, task_id],
        )?;
        self.read_task_run(run_id, task_id)
    }

    fn read_task_run(&self, run_id: i64, task_id: i64) -> rusqlite::Result<RunSnapshot> {
        let run = self.read(run_id)?;
        if run.tasks.iter().any(|task| task.id == task_id) {
            return Ok(run);
        }
        Err(rusqlite::Error::QueryReturnedNoRows)
    }

    pub(super) fn is_cancelling(&self, claim: &Claim) -> rusqlite::Result<bool> {
        self.db.query_row(
            "SELECT status IN ('cancelling', 'watchdogPaused') FROM tasks WHERE id = ?1 AND attempt = ?2",
            params![claim.task_id, claim.attempt],
            |row| row.get(0),
        )
    }

    pub(super) fn claim(&mut self) -> rusqlite::Result<Option<Claim>> {
        let transaction = self.db.transaction()?;
        let row_data = transaction
            .query_row(
                "SELECT t.id, t.attempt + (1 - t.local_test), r.id, r.workspace, r.goal, r.model, t.input, t.input_cursor,
                 t.local_test, a.outcome, t.mandate_id
             FROM tasks t JOIN runs r ON r.id = t.run_id
             LEFT JOIN attempts a ON a.task_id = t.id AND a.number = t.attempt
             WHERE t.status = 'queued' ORDER BY t.queued_at, t.id LIMIT 1",
                [],
                |row| {
                    Ok((
                        Claim {
                            task_id: row.get(0)?,
                            attempt: row.get(1)?,
                            run_id: row.get(2)?,
                            workspace: row.get(3)?,
                            goal: row.get(4)?,
                            model: decode(row, 5)?,
                            input: decode(row, 6)?,
                            input_cursor: row.get(7)?,
                            local_test: if row.get::<_, bool>(8)? {
                                Some(
                                    decode::<Outcome>(row, 9)?
                                        .report()
                                        .ok_or(rusqlite::Error::QueryReturnedNoRows)?
                                        .clone(),
                                )
                            } else {
                                None
                            },
                            mandate: None,
                        },
                        row.get::<_, Option<i64>>(10)?,
                    ))
                },
            )
            .optional()?;
        let claim = match row_data {
            Some((mut claim, mandate_id)) => {
                claim.mandate = mandate_id
                    .map(|mid| read_mandate_conn(&transaction, mid))
                    .transpose()?
                    .flatten();
                transaction.execute(
                    "UPDATE tasks SET status = 'running', attempt = ?2, queued_at = NULL, progress = NULL,
                                      watchdog_nudges = CASE WHEN ?3 = 0 THEN 0 ELSE watchdog_nudges END
                     WHERE id = ?1",
                    params![claim.task_id, claim.attempt, if claim.local_test.is_some() { 1 } else { 0 }],
                )?;
                if claim.local_test.is_none() {
                    transaction.execute(
                        "INSERT INTO attempts (task_id, number) VALUES (?1, ?2)",
                        params![claim.task_id, claim.attempt],
                    )?;
                }
                Some(claim)
            }
            None => None,
        };
        transaction.commit()?;
        Ok(claim)
    }

    pub(super) fn finish(&mut self, claim: &Claim, outcome: &Outcome) -> rusqlite::Result<()> {
        let transaction = self.db.transaction()?;
        let current = transaction
            .query_row(
                "SELECT t.status = 'cancelling', t.input, r.origin, r.workspace
                 FROM tasks t JOIN runs r ON r.id = t.run_id
                 WHERE t.id = ?1 AND t.attempt = ?2 AND t.status IN ('running', 'cancelling', 'verifying')",
                params![claim.task_id, claim.attempt],
                |row| {
                    Ok((
                        row.get::<_, bool>(0)?,
                        decode::<TaskInput>(row, 1)?,
                        decode::<Origin>(row, 2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?;
        if let Some((cancelled, current, origin, workspace)) = current {
            let cancelled_outcome =
                claim
                    .local_test
                    .as_ref()
                    .map_or(Outcome::Cancelled, |report| Outcome::NeedsReview {
                        report: report.clone(),
                    });
            let outcome = if cancelled {
                &cancelled_outcome
            } else {
                outcome
            };
            transaction.execute(
                "UPDATE attempts SET outcome = ?3, finished_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)
                 WHERE task_id = ?1 AND number = ?2",
                params![claim.task_id, claim.attempt, encode(outcome)?],
            )?;
            let latest: i64 = transaction.query_row(
                "SELECT COALESCE(MAX(id), 0) FROM task_inputs WHERE task_id = ?1",
                [claim.task_id],
                |row| row.get(0),
            )?;
            let (cursor, next) = match outcome {
                _ if cancelled => (claim.input_cursor, outcome.status()),
                _ if current.access != claim.input.access => (claim.input_cursor, "queued"),
                Outcome::Succeeded { report }
                | Outcome::AwaitingReview { report }
                | Outcome::NeedsReview { report } => {
                    let cursor = report
                        .input_cursor
                        .clamp(claim.input_cursor, latest.max(claim.input_cursor));
                    let status = if latest > cursor {
                        "queued"
                    } else {
                        outcome.status()
                    };
                    (cursor, status)
                }
                Outcome::AwaitingAnswer { report, .. } | Outcome::WatchdogPaused { report, .. } => {
                    let cursor = report
                        .as_ref()
                        .map_or(claim.input_cursor, |r| {
                            r.input_cursor
                                .clamp(claim.input_cursor, latest.max(claim.input_cursor))
                        });
                    (cursor, outcome.status())
                }
                _ => (claim.input_cursor, outcome.status()),
            };
            transaction.execute(
                &format!(
                    "UPDATE tasks SET status = ?2, input_cursor = ?3, local_test = 0, progress = NULL,
                 queued_at = CASE WHEN ?2 = 'queued' THEN {QUEUE_ORDER} END WHERE id = ?1"
                ),
                params![claim.task_id, next, cursor],
            )?;
            record_finish_side_effects(
                &transaction,
                claim,
                &current,
                &origin,
                &workspace,
                outcome,
                next,
            )?;
        }
        transaction.commit()
    }

    pub(super) fn pause_by_watchdog(
        &mut self,
        task_id: i64,
        attempt: i64,
        reason: &str,
        suggestion: &str,
    ) -> rusqlite::Result<Option<i64>> {
        let tx = self.db.transaction()?;
        let run_id: Option<i64> = tx
            .query_row(
                "SELECT run_id FROM tasks WHERE id = ?1 AND attempt = ?2 AND status = 'running'",
                params![task_id, attempt],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(run_id) = run_id {
            let outcome = Outcome::WatchdogPaused {
                reason: reason.to_owned(),
                suggestion: suggestion.to_owned(),
                report: None,
            };
            tx.execute(
                "UPDATE attempts SET outcome = ?3, finished_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)
                 WHERE task_id = ?1 AND number = ?2",
                params![task_id, attempt, encode(&outcome)?],
            )?;
            tx.execute(
                "UPDATE tasks SET status = 'watchdogPaused', progress = NULL WHERE id = ?1",
                [task_id],
            )?;
            let _ = record_event_conn(&tx, task_id, attempt, "watchdog_pause", reason, Some(suggestion));
            let _ = enqueue_conn(
                &tx,
                "notification",
                &format!("attention:watchdog:{task_id}:{attempt}"),
                &serde_json::json!({ "kind": "watchdogAlert", "taskId": task_id, "runId": run_id, "reason": reason }),
            );
        }
        tx.commit()?;
        Ok(run_id)
    }

    pub(super) fn inject_watchdog_nudge(
        &mut self,
        task_id: i64,
        attempt: i64,
        nudge: &str,
    ) -> rusqlite::Result<Option<i64>> {
        let tx = self.db.transaction()?;
        let row: Option<(i64, String, String)> = tx
            .query_row(
                "SELECT r.id, r.workspace, r.origin FROM tasks t JOIN runs r ON r.id = t.run_id
                 WHERE t.id = ?1 AND t.attempt = ?2 AND t.status = 'running'",
                params![task_id, attempt],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some((run_id, workspace, origin_json)) = row else {
            tx.commit()?;
            return Ok(None);
        };
        let origin: Origin = serde_json::from_str(&origin_json).unwrap_or(Origin::Workspace {
            path: workspace.clone(),
        });
        let chat_id = origin
            .chat_id()
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("watchdog-{task_id}"));
        tx.execute(
            "INSERT OR IGNORE INTO agent_chats (id, workspace, title) VALUES (?1, ?2, ?3)",
            params![chat_id, workspace, format!("工单 #{task_id}")],
        )?;
        let req_id = format!(
            "watchdog-nudge-{task_id}-{attempt}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let msg = format!("[Watchdog 纠偏提示] {nudge}");
        tx.execute(
            "INSERT INTO agent_turns (chat_id, request_id, message, state, reply, target_task_id)
             VALUES (?1, ?2, ?3, 'ready', '', ?4)",
            params![chat_id, req_id, msg, task_id],
        )?;
        let turn_id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO task_inputs (task_id, turn_id) VALUES (?1, ?2)",
            params![task_id, turn_id],
        )?;
        tx.execute(
            "UPDATE tasks SET watchdog_nudges = watchdog_nudges + 1 WHERE id = ?1",
            [task_id],
        )?;
        let _ = record_event_conn(&tx, task_id, attempt, "watchdog_nudge", nudge, None);
        tx.commit()?;
        Ok(Some(run_id))
    }

    pub(super) fn inputs_after(
        &self,
        task_id: i64,
        cursor: i64,
    ) -> rusqlite::Result<Vec<TaskInputMessage>> {
        let mut query = self.db.prepare(
            "SELECT i.id, t.message FROM task_inputs i JOIN agent_turns t ON t.id = i.turn_id
             WHERE i.task_id = ?1 AND i.id > ?2 ORDER BY i.id LIMIT 16",
        )?;
        let rows = query.query_map(params![task_id, cursor], |row| {
            Ok(TaskInputMessage {
                id: row.get(0)?,
                text: row.get(1)?,
            })
        })?;
        rows.collect()
    }
}

fn record_finish_side_effects(
    tx: &rusqlite::Transaction<'_>,
    claim: &Claim,
    input: &TaskInput,
    origin: &Origin,
    workspace: &str,
    outcome: &Outcome,
    next_status: &str,
) -> rusqlite::Result<()> {
    match outcome {
        Outcome::AwaitingAnswer { question, .. } => {
            let _ = record_event_conn(
                tx,
                claim.task_id,
                claim.attempt,
                "question",
                &question.question,
                None,
            );
            let _ = enqueue_conn(
                tx,
                "notification",
                &format!("attention:answer:{}:{}", claim.task_id, claim.attempt),
                &serde_json::json!({
                    "kind": "awaitingAnswer",
                    "runId": claim.run_id,
                    "taskId": claim.task_id,
                    "question": question.question,
                }),
            );
        }
        Outcome::WatchdogPaused {
            reason, suggestion, ..
        } => {
            let _ = record_event_conn(
                tx,
                claim.task_id,
                claim.attempt,
                "watchdog_pause",
                reason,
                Some(suggestion),
            );
            let _ = enqueue_conn(
                tx,
                "notification",
                &format!("attention:watchdog:{}:{}", claim.task_id, claim.attempt),
                &serde_json::json!({
                    "kind": "watchdogAlert",
                    "runId": claim.run_id,
                    "taskId": claim.task_id,
                    "reason": reason,
                }),
            );
        }
        Outcome::AwaitingReview { report } | Outcome::Succeeded { report } => {
            let files = report
                .changes
                .as_ref()
                .map(|c| c.files.clone())
                .unwrap_or_default();
            if next_status == "awaitingReview" {
                let _ = record_event_conn(
                    tx,
                    claim.task_id,
                    claim.attempt,
                    "verify",
                    &format!("补丁已通过校验（{} 个文件），等待人工审阅落地", files.len()),
                    None,
                );
                let _ = enqueue_conn(
                    tx,
                    "notification",
                    &format!("attention:review:{}:{}", claim.task_id, claim.attempt),
                    &serde_json::json!({
                        "kind": "awaitingReview",
                        "runId": claim.run_id,
                        "taskId": claim.task_id,
                    }),
                );
            }
            if !report.text.trim().is_empty() {
                let _ = enqueue_conn(
                    tx,
                    "memoryDistill",
                    &format!("memory:{}:{}", claim.task_id, claim.attempt),
                    &MemoryDistillPayload {
                        workspace: workspace.to_owned(),
                        task_id: claim.task_id,
                        title: input.title.clone(),
                        summary: report.text.clone(),
                        files,
                    },
                );
            }
            if let Origin::Source {
                source_id,
                thread_id,
            } = origin
            {
                let _ = enqueue_conn(
                    tx,
                    "sourceReply",
                    &format!("source-reply:{}:{}", claim.task_id, claim.attempt),
                    &SourceReplyPayload {
                        source_id: *source_id,
                        thread_id: thread_id.clone(),
                        body: report.text.chars().take(4000).collect(),
                    },
                );
            }
        }
        Outcome::NeedsReview { .. } | Outcome::Failed { .. } => {
            let _ = enqueue_conn(
                tx,
                "notification",
                &format!("attention:failed:{}:{}", claim.task_id, claim.attempt),
                &serde_json::json!({
                    "kind": "blocked",
                    "runId": claim.run_id,
                    "taskId": claim.task_id,
                }),
            );
        }
        _ => {}
    }
    Ok(())
}
