use rusqlite::{params, Connection, OptionalExtension};

use super::model::{Claim, Outcome, RunSnapshot, TaskInputMessage};
use super::store::{decode, encode, Store};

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
             (SELECT id, attempt FROM tasks WHERE status IN ('running', 'cancelling'))",
            [encode(&Outcome::Interrupted)?],
        )?;
        transaction.execute(
            "UPDATE tasks SET status = 'interrupted' WHERE status IN ('running', 'cancelling')",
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
                      WHERE run_id = ?1 AND status = 'draft'"
            ),
            [run_id],
        )?;
        Ok(())
    }

    pub(super) fn retry(
        &self,
        run_id: i64,
        task_id: i64,
        attempt: i64,
    ) -> rusqlite::Result<RunSnapshot> {
        self.db.execute(
            &format!("UPDATE tasks SET status = 'queued', queued_at = {QUEUE_ORDER}
                      WHERE run_id = ?1 AND id = ?2 AND attempt = ?3 AND status IN ('failed', 'interrupted')"),
            params![run_id, task_id, attempt],
        )?;
        self.read_task_run(run_id, task_id)
    }

    pub(super) fn cancel(&self, run_id: i64, task_id: i64) -> rusqlite::Result<RunSnapshot> {
        self.db.execute(
            "UPDATE tasks SET status = CASE
                 WHEN status = 'running' THEN 'cancelling'
                 WHEN local_test = 1 THEN 'failed'
                 ELSE 'cancelled' END,
                 local_test = CASE WHEN status = 'running' THEN local_test ELSE 0 END,
                 queued_at = NULL
             WHERE run_id = ?1 AND id = ?2 AND status IN ('draft', 'queued', 'running')",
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
            "SELECT status = 'cancelling' FROM tasks WHERE id = ?1 AND attempt = ?2",
            params![claim.task_id, claim.attempt],
            |row| row.get(0),
        )
    }

    pub(super) fn claim(&mut self) -> rusqlite::Result<Option<Claim>> {
        let transaction = self.db.transaction()?;
        let claim = transaction
            .query_row(
                "SELECT t.id, t.attempt + (1 - t.local_test), r.id, r.workspace, r.goal, r.model, t.input, t.input_cursor,
                 t.local_test, a.outcome
             FROM tasks t JOIN runs r ON r.id = t.run_id
             LEFT JOIN attempts a ON a.task_id = t.id AND a.number = t.attempt
             WHERE t.status = 'queued' ORDER BY t.queued_at, t.id LIMIT 1",
                [],
                |row| {
                    Ok(Claim {
                        task_id: row.get(0)?,
                        attempt: row.get(1)?,
                        run_id: row.get(2)?,
                        workspace: row.get(3)?,
                        goal: row.get(4)?,
                        model: decode(row, 5)?,
                        input: decode(row, 6)?,
                        input_cursor: row.get(7)?,
                        local_test: if row.get::<_, bool>(8)? {
                            Some(decode::<Outcome>(row, 9)?.report().ok_or(rusqlite::Error::QueryReturnedNoRows)?.clone())
                        } else { None },
                    })
                },
            )
            .optional()?;
        if let Some(claim) = &claim {
            transaction.execute(
                "UPDATE tasks SET status = 'running', attempt = ?2, queued_at = NULL WHERE id = ?1",
                params![claim.task_id, claim.attempt],
            )?;
            if claim.local_test.is_none() {
                transaction.execute(
                    "INSERT INTO attempts (task_id, number) VALUES (?1, ?2)",
                    params![claim.task_id, claim.attempt],
                )?;
            }
        }
        transaction.commit()?;
        Ok(claim)
    }

    pub(super) fn finish(&mut self, claim: &Claim, outcome: &Outcome) -> rusqlite::Result<()> {
        let transaction = self.db.transaction()?;
        let current = transaction
            .query_row(
                "SELECT status = 'cancelling', input FROM tasks
             WHERE id = ?1 AND attempt = ?2 AND status IN ('running', 'cancelling')",
                params![claim.task_id, claim.attempt],
                |row| {
                    Ok((
                        row.get::<_, bool>(0)?,
                        decode::<super::model::TaskInput>(row, 1)?,
                    ))
                },
            )
            .optional()?;
        if let Some((cancelled, current)) = current {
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
                Outcome::Succeeded { report } | Outcome::NeedsReview { report } => {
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
                _ => (claim.input_cursor, outcome.status()),
            };
            transaction.execute(
                &format!(
                    "UPDATE tasks SET status = ?2, input_cursor = ?3, local_test = 0,
                 queued_at = CASE WHEN ?2 = 'queued' THEN {QUEUE_ORDER} END WHERE id = ?1"
                ),
                params![claim.task_id, next, cursor],
            )?;
        }
        transaction.commit()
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
