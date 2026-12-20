use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::engine::Engine;
use super::store::Store;
use super::{string_error, Host};

const POLL_INTERVAL: Duration = Duration::from_secs(3);
const MAX_ATTEMPTS: i64 = 5;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OutboxEffect {
    pub id: i64,
    pub kind: String,
    pub dedupe_key: String,
    pub payload: String,
    pub attempts: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MemoryDistillPayload {
    pub workspace: String,
    pub task_id: i64,
    pub title: String,
    pub summary: String,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceReplyPayload {
    pub source_id: i64,
    pub thread_id: String,
    pub body: String,
}

pub(super) fn enqueue_conn(
    conn: &Connection,
    kind: &str,
    dedupe_key: &str,
    payload: &impl Serialize,
) -> rusqlite::Result<bool> {
    let body = serde_json::to_string(payload)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    let inserted = conn.execute(
        "INSERT OR IGNORE INTO outbox_effects (kind, dedupe_key, payload, status, next_attempt_at)
         VALUES (?1, ?2, ?3, 'pending', 0)",
        params![kind, dedupe_key, body],
    )?;
    Ok(inserted == 1)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

impl Store {
    pub(super) fn recover_outbox(&self) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE outbox_effects SET status = 'pending' WHERE status = 'processing'",
            [],
        )?;
        Ok(())
    }

    pub(super) fn claim_outbox(&mut self) -> rusqlite::Result<Option<OutboxEffect>> {
        let now = now_ms();
        let tx = self.db.transaction()?;
        let effect = tx
            .query_row(
                "SELECT id, kind, dedupe_key, payload, attempts FROM outbox_effects
                 WHERE status IN ('pending', 'failed') AND attempts < ?1 AND next_attempt_at <= ?2
                 ORDER BY id LIMIT 1",
                params![MAX_ATTEMPTS, now],
                |row| {
                    Ok(OutboxEffect {
                        id: row.get(0)?,
                        kind: row.get(1)?,
                        dedupe_key: row.get(2)?,
                        payload: row.get(3)?,
                        attempts: row.get(4)?,
                    })
                },
            )
            .optional()?;
        if let Some(effect) = &effect {
            tx.execute(
                "UPDATE outbox_effects SET status = 'processing', attempts = attempts + 1
                 WHERE id = ?1",
                [effect.id],
            )?;
        }
        tx.commit()?;
        Ok(effect)
    }

    pub(super) fn complete_outbox(&self, id: i64) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE outbox_effects SET status = 'done', last_error = NULL, completed_at = ?2
             WHERE id = ?1",
            params![id, now_ms()],
        )?;
        Ok(())
    }

    pub(super) fn fail_outbox(&self, id: i64, attempts: i64, error: &str) -> rusqlite::Result<()> {
        let backoff_ms = (1_i64 << attempts.clamp(0, 6)) * 5_000;
        self.db.execute(
            "UPDATE outbox_effects SET status = 'failed', last_error = ?2, next_attempt_at = ?3
             WHERE id = ?1",
            params![id, error, now_ms() + backoff_ms],
        )?;
        Ok(())
    }
}

pub(super) async fn serve(app: Host, engine: Arc<Engine>) {
    loop {
        match engine
            .access(|store| store.claim_outbox().map_err(string_error))
            .await
        {
            Ok(Some(effect)) => {
                let result = dispatch(&app, &engine, &effect).await;
                let id = effect.id;
                let attempts = effect.attempts;
                match result {
                    Ok(()) => {
                        let _ = engine
                            .access(move |store| store.complete_outbox(id).map_err(string_error))
                            .await;
                    }
                    Err(error) => {
                        let _ = engine
                            .access(move |store| {
                                store.fail_outbox(id, attempts, &error).map_err(string_error)
                            })
                            .await;
                    }
                }
                continue;
            }
            Ok(None) => {}
            Err(error) => eprintln!("Piazza outbox poll: {error}"),
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

async fn dispatch(app: &Host, engine: &Arc<Engine>, effect: &OutboxEffect) -> Result<(), String> {
    match effect.kind.as_str() {
        "memoryDistill" => {
            let item: MemoryDistillPayload =
                serde_json::from_str(&effect.payload).map_err(|e| e.to_string())?;
            tokio::task::spawn_blocking(move || distill_memory(&item))
                .await
                .map_err(|e| e.to_string())??;
            Ok(())
        }
        "sourceReply" => {
            let reply: SourceReplyPayload =
                serde_json::from_str(&effect.payload).map_err(|e| e.to_string())?;
            super::sources::send_source_reply(app, engine, &reply).await
        }
        "notification" => {
            let value: serde_json::Value =
                serde_json::from_str(&effect.payload).unwrap_or_else(|_| serde_json::json!({}));
            let _ = app.emit("super-agent://attention", value);
            Ok(())
        }
        _ => Ok(()),
    }
}

fn distill_memory(item: &MemoryDistillPayload) -> Result<(), String> {
    if item.summary.trim().len() < 16 {
        return Ok(());
    }
    let files_line = if item.files.is_empty() {
        String::new()
    } else {
        format!("\n\n涉及文件：{}", item.files.join("、"))
    };
    let input = crate::memory::SaveMemoryInput {
        scope: "project".into(),
        id: Some(format!("super-agent-ticket-{}", item.task_id)),
        title: format!("工单 #{} · {}", item.task_id, item.title),
        category: Some("decision".into()),
        summary: Some(item.summary.chars().take(180).collect()),
        tags: Some(vec!["super-agent".into()]),
        content: format!("{}{files_line}", item.summary.chars().take(1800).collect::<String>()),
    };
    crate::memory::save(Some(item.workspace.as_str()), input).map(|_| ())
}
