use std::sync::Arc;

use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use super::Host;

use super::chat::{request, CHAT_CHANGED};
use super::chat_store::Reply;
use super::diagnostics;
use super::engine::Engine;
use super::live_reply::{ReplyStream, ReplyTarget};
use super::model::{Outcome, RunSnapshot, TaskSnapshot, TaskStatus};
use super::store::{encode, Store};
use super::{engine, string_error};

const READY: &str = "r.revision IS NOT t.delivery_revision
    AND NOT EXISTS (SELECT 1 FROM tasks WHERE run_id = r.id
                    AND status IN ('draft', 'awaitingApproval', 'queued', 'running', 'cancelling', 'awaitingAnswer', 'watchdogPaused', 'verifying'))";

pub(super) fn schedule(app: Host, run_id: i64) {
    tokio::spawn(async move {
        if let Err(error) = deliver(&app, run_id).await {
            eprintln!("Piazza Super Agent delivery {run_id}: {error}");
        }
    });
}

pub(super) async fn resume(app: &Host, engine: &Arc<Engine>) {
    match engine
        .access(|store| store.pending_deliveries().map_err(string_error))
        .await
    {
        Ok(ids) => {
            for id in ids {
                schedule(app.clone(), id);
            }
        }
        Err(error) => eprintln!("Piazza Super Agent delivery startup: {error}"),
    }
}

async fn deliver(app: &Host, run_id: i64) -> Result<(), String> {
    let engine = engine(app).await?;
    let Some((chat_id, message, run)) = engine
        .access(move |store| store.claim_delivery(run_id).map_err(string_error))
        .await?
    else {
        return Ok(());
    };
    let revision = run.revision;
    let mut stream = ReplyStream::new(app, &chat_id, ReplyTarget::Delivery { run_id, revision });
    let reply = match summarize(app, &engine, &message, &run, &mut stream).await {
        Ok(reply) => reply,
        Err(error) => {
            diagnostics::record("delivery", &format!("run={run_id}"), &error);
            eprintln!("Piazza Super Agent summary {run_id}: {error}");
            fallback(&run)
        }
    };
    if engine
        .access(move |store| {
            store
                .finish_delivery(run_id, revision, &reply)
                .map_err(string_error)
        })
        .await?
    {
        let _ = app.emit(CHAT_CHANGED, &chat_id);
    }
    Ok(())
}

async fn summarize(
    app: &Host,
    engine: &Engine,
    message: &str,
    run: &RunSnapshot,
    stream: &mut ReplyStream<'_>,
) -> Result<Reply, String> {
    if !run
        .tasks
        .iter()
        .any(|task| task.outcome.as_ref().and_then(Outcome::report).is_some())
    {
        return Ok(fallback(run));
    }
    let _permit = engine
        .deliveries
        .acquire()
        .await
        .map_err(|error| error.to_string())?;
    let runtime = app.runtime().clone();
    let reports: Vec<_> = run.tasks.iter().map(report_context).collect();
    let reply: Reply = request(
        &runtime,
        &run.workspace,
        json!({
            "kind": "summarize",
            "model": run.model,
            "thinkingLevel": run.model.thinking_level,
            "message": message,
            "goal": run.goal,
            "reports": reports,
        }),
        stream,
    )
    .await?;
    reply.validated()
}

fn report_context(task: &TaskSnapshot) -> Value {
    let result = match task.outcome.as_ref() {
        Some(
            Outcome::Succeeded { report }
            | Outcome::AwaitingReview { report }
            | Outcome::NeedsReview { report },
        ) => Some(report.text.chars().take(12_000).collect::<String>()),
        Some(Outcome::Failed { error }) => Some(error.chars().take(400).collect()),
        _ => None,
    };
    let changes = task
        .outcome
        .as_ref()
        .and_then(Outcome::report)
        .and_then(|report| report.changes.as_ref());
    json!({ "title": task.input.title, "status": task.status, "result": result, "changes": changes })
}

fn fallback(run: &RunSnapshot) -> Reply {
    let reports = run
        .tasks
        .iter()
        .filter(|task| task.outcome.as_ref().and_then(Outcome::report).is_some())
        .count();
    let reply = if reports == 0 {
        if run
            .tasks
            .iter()
            .all(|task| task.status == TaskStatus::Cancelled)
        {
            "这次委派已取消。".into()
        } else {
            "这次委派没有拿到结果。可以在任务工作台查看原因或重试。".into()
        }
    } else {
        format!("已收到 {reports} 项任务结果。可以展开委派记录查看各项结果。")
    };
    Reply {
        reply,
        suggestions: Vec::new(),
    }
}

impl Store {
    fn pending_deliveries(&self) -> rusqlite::Result<Vec<i64>> {
        let mut query = self.db.prepare(&format!(
            "SELECT r.id FROM agent_turns t JOIN runs r ON r.id = t.run_id WHERE {READY}"
        ))?;
        let rows = query.query_map([], |row| row.get(0))?;
        rows.collect()
    }

    pub(super) fn claim_delivery(
        &mut self,
        run_id: i64,
    ) -> rusqlite::Result<Option<(String, String, RunSnapshot)>> {
        let reserved: Option<(String, String)> = self.db.query_row(&format!(
            "UPDATE agent_turns AS t SET delivery_revision = r.revision, delivery = NULL, delivery_after = NULL
             FROM runs r WHERE t.run_id = ?1 AND t.run_id = r.id AND {READY}
             RETURNING chat_id, message"
        ), [run_id], |row| Ok((row.get(0)?, row.get(1)?))).optional()?;
        reserved
            .map(|(chat, message)| Ok((chat, message, self.read(run_id)?)))
            .transpose()
    }

    pub(super) fn finish_delivery(
        &self,
        run_id: i64,
        revision: i64,
        reply: &Reply,
    ) -> rusqlite::Result<bool> {
        let updated = self.db.execute(
            "UPDATE agent_turns AS t SET delivery = ?3,
               delivery_after = (SELECT MAX(id) FROM agent_turns WHERE chat_id = t.chat_id)
             WHERE t.run_id = ?1 AND t.delivery_revision = ?2 AND t.delivery IS NULL
               AND EXISTS (SELECT 1 FROM runs WHERE id = ?1 AND revision = ?2)",
            params![run_id, revision, encode(reply)?],
        )?;
        Ok(updated == 1)
    }
}
