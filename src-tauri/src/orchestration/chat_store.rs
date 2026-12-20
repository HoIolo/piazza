use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::domain::{AutonomyLevel, MandateDraft};
use super::model::{
    bounded, normalize_thinking_level, Draft, ModelRef, Outcome, TaskAccess, TaskInput,
};
use super::origin::{workspace_path, Origin};
use super::queue::QUEUE_ORDER;
use super::store::{decode, encode, Store};
use super::subscriptions::record_event_conn;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Message {
    pub(crate) chat_id: String,
    pub(crate) request_id: String,
    pub(crate) workspace: String,
    pub(crate) text: String,
    pub(crate) model: ModelRef,
    pub(crate) target_task_id: Option<i64>,
}

impl Message {
    pub(super) fn validated(mut self) -> Result<Self, String> {
        bounded("会话 ID", &self.chat_id, 128)?;
        bounded("请求 ID", &self.request_id, 123)?;
        bounded("消息", &self.text, 32_000)?;
        bounded("模型服务商", &self.model.provider, 128)?;
        bounded("模型 ID", &self.model.id, 256)?;
        self.model.thinking_level = self
            .model
            .thinking_level
            .as_deref()
            .and_then(normalize_thinking_level);
        self.workspace = workspace_path(&self.workspace)?;
        Ok(self)
    }
}

#[derive(Serialize)]
pub(crate) struct Chat {
    pub(crate) id: String,
    pub(crate) workspace: String,
    pub(crate) title: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Turn {
    pub(crate) id: i64,
    pub(crate) message: String,
    pub(crate) state: String,
    pub(crate) reply: Option<String>,
    pub(crate) run_id: Option<i64>,
    pub(crate) error: Option<String>,
    pub(crate) suggestions: Vec<Suggestion>,
    pub(crate) delivery: Option<Reply>,
    pub(crate) delivery_after: Option<i64>,
    pub(crate) target_task_id: Option<i64>,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct Suggestion {
    #[serde(default)]
    pub(crate) label: String,
    #[serde(default)]
    pub(crate) prompt: String,
}

#[derive(Deserialize, Serialize, Default)]
pub(crate) struct Reply {
    #[serde(default, deserialize_with = "deserialize_null_string")]
    pub(crate) reply: String,
    #[serde(default, deserialize_with = "deserialize_lenient_suggestions")]
    pub(crate) suggestions: Vec<Suggestion>,
}

fn deserialize_null_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

fn deserialize_lenient_suggestions<'de, D>(deserializer: D) -> Result<Vec<Suggestion>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let Ok(value) = serde_json::Value::deserialize(deserializer) else {
        return Ok(Vec::new());
    };
    let Some(arr) = value.as_array() else {
        return Ok(Vec::new());
    };
    Ok(arr
        .iter()
        .filter_map(|item| {
            let label = item.get("label")?.as_str()?.trim().to_owned();
            let prompt = item.get("prompt")?.as_str()?.trim().to_owned();
            if label.is_empty() || prompt.is_empty() {
                None
            } else {
                Some(Suggestion { label, prompt })
            }
        })
        .collect())
}

impl Reply {
    pub(super) fn validated(mut self) -> Result<Self, String> {
        let trimmed = self.reply.trim();
        if trimmed.is_empty() {
            return Err("回复内容不能为空".into());
        }
        if trimmed.chars().count() > 32_000 {
            let mut clipped: String = trimmed.chars().take(31_999).collect();
            clipped.push('…');
            self.reply = clipped;
        }
        self.suggestions = self
            .suggestions
            .into_iter()
            .filter_map(|mut item| {
                let label = item.label.trim();
                let prompt = item.prompt.trim();
                if label.is_empty() || prompt.is_empty() {
                    return None;
                }
                item.label = clip_with_ellipsis(label, 40);
                item.prompt = clip_with_ellipsis(prompt, 800);
                Some(item)
            })
            .take(3)
            .collect();
        Ok(self)
    }
}

pub(super) fn clip_with_ellipsis(raw: &str, max_chars: usize) -> String {
    let trimmed = raw.trim();
    if trimmed.chars().take(max_chars + 1).count() <= max_chars {
        return trimmed.to_owned();
    }
    let keep = max_chars.saturating_sub(1);
    let mut out: String = trimmed.chars().take(keep).collect();
    out.push('…');
    out
}

const TURN_COLUMNS: &str = "t.id, t.message, t.state, t.reply, t.run_id, t.error, t.reply_options,
    CASE WHEN t.delivery_revision = r.revision THEN t.delivery END, t.delivery_after, t.target_task_id";

impl Store {
    pub(super) fn chats(&self) -> rusqlite::Result<Vec<Chat>> {
        let mut query = self.db.prepare(
            "SELECT c.id, c.workspace, c.title FROM agent_chats c
             ORDER BY (SELECT MAX(t.id) FROM agent_turns t WHERE t.chat_id = c.id) DESC",
        )?;
        let rows = query.query_map([], |row| {
            Ok(Chat {
                id: row.get(0)?,
                workspace: row.get(1)?,
                title: row.get(2)?,
            })
        })?;
        rows.collect()
    }

    pub(super) fn turns(&self, chat_id: &str) -> rusqlite::Result<Vec<Turn>> {
        let mut query = self.db.prepare(&format!(
            "SELECT {TURN_COLUMNS} FROM agent_turns t LEFT JOIN runs r ON r.id = t.run_id
             WHERE t.chat_id = ?1 ORDER BY t.id",
        ))?;
        let rows = query.query_map([chat_id], read_turn)?;
        rows.collect()
    }

    pub(super) fn start_turn(&mut self, message: &Message) -> rusqlite::Result<Option<i64>> {
        let tx = self.db.transaction()?;
        let title: String = message
            .text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(48)
            .collect();
        tx.execute(
            "INSERT OR IGNORE INTO agent_chats (id, workspace, title) VALUES (?1, ?2, ?3)",
            params![message.chat_id, message.workspace, title],
        )?;
        let workspace: String = tx.query_row(
            "SELECT workspace FROM agent_chats WHERE id = ?1",
            [&message.chat_id],
            |row| row.get(0),
        )?;
        if workspace != message.workspace {
            return Err(rusqlite::Error::InvalidParameterName(
                "会话的工作目录已固定".into(),
            ));
        }
        let prior: Option<(String, Option<i64>)> = tx
            .query_row(
                "SELECT message, target_task_id FROM agent_turns WHERE chat_id = ?1 AND request_id = ?2",
                params![message.chat_id, message.request_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((previous, target)) = prior {
            return if previous == message.text
                && (message.target_task_id.is_none() || target == message.target_task_id)
            {
                Ok(None)
            } else {
                Err(rusqlite::Error::InvalidParameterName(
                    "该请求 ID 已用于另一条消息".into(),
                ))
            };
        }
        let busy: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM agent_turns WHERE chat_id = ?1 AND state = 'planning')",
            [&message.chat_id],
            |row| row.get(0),
        )?;
        if busy {
            return Err(rusqlite::Error::InvalidParameterName(
                "请等当前消息处理完成".into(),
            ));
        }
        tx.execute(
            "INSERT INTO agent_turns (chat_id, request_id, message, state, target_task_id) VALUES (?1, ?2, ?3, 'planning', ?4)",
            params![message.chat_id, message.request_id, message.text, message.target_task_id],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(Some(id))
    }

    pub(super) fn continue_turn(
        &mut self,
        id: i64,
        origin: Origin,
        task_id: i64,
        upgrade: bool,
    ) -> Result<i64, String> {
        let tx = self.db.transaction().map_err(super::string_error)?;
        let row: Option<(i64, String, TaskInput)> = tx
            .query_row(
                "SELECT t.run_id, t.status, t.input FROM tasks t JOIN runs r ON r.id = t.run_id
             WHERE t.id = ?1 AND r.origin = ?2",
                params![task_id, encode(&origin).map_err(super::string_error)?],
                |row| Ok((row.get(0)?, row.get(1)?, decode(row, 2)?)),
            )
            .optional()
            .map_err(super::string_error)?;
        let (run_id, status, mut task) = row.ok_or("该任务不属于当前对话")?;
        if matches!(status.as_str(), "draft" | "awaitingApproval" | "cancelling") {
            return Err("该任务目前无法接收新指令".into());
        }
        tx.execute(
            "INSERT INTO task_inputs (task_id, turn_id) VALUES (?1, ?2)",
            params![task_id, id],
        )
        .map_err(super::string_error)?;
        if upgrade && task.access == TaskAccess::ReadOnly {
            task.access = TaskAccess::WorkspaceCopy;
            let workspace: String = tx
                .query_row("SELECT workspace FROM runs WHERE id = ?1", [run_id], |r| {
                    r.get(0)
                })
                .map_err(super::string_error)?;
            let policy = super::domain::WorkspacePolicy::default_for(workspace);
            let mandate_draft = MandateDraft::for_task(
                &policy,
                &task.access,
                "user_upgrade",
                "用户追加工单要求升级为隔离副本修改",
            );
            let mandate_id = Self::insert_mandate(&tx, &mandate_draft).map_err(super::string_error)?;
            tx.execute(
                "UPDATE tasks SET input = ?2, mandate_id = ?3 WHERE id = ?1",
                params![task_id, encode(&task).map_err(super::string_error)?, mandate_id],
            )
            .map_err(super::string_error)?;
            let _ = record_event_conn(
                &tx,
                task_id,
                0,
                "mandate",
                "工单已升级为隔离副本修改权限（签发新授权契约）",
                None,
            );
        }
        tx.execute(
            &format!(
                "UPDATE tasks SET status = 'queued', queued_at = {QUEUE_ORDER}, progress = NULL
             WHERE id = ?1 AND status IN ('succeeded', 'awaitingReview', 'awaitingAnswer', 'watchdogPaused', 'failed', 'cancelled', 'interrupted')"
            ),
            [task_id],
        )
        .map_err(super::string_error)?;
        tx.execute(
            "UPDATE runs SET revision = revision + 1 WHERE id = ?1",
            [run_id],
        )
        .map_err(super::string_error)?;
        tx.execute(
            "UPDATE agent_turns SET state = 'ready', reply = ?2, target_task_id = ?3 WHERE id = ?1",
            params![id, format!("已把补充要求交给「{}」。", task.title), task_id],
        )
        .map_err(super::string_error)?;
        tx.commit().map_err(super::string_error)?;
        Ok(run_id)
    }

    pub(super) fn finish_turn(
        &mut self,
        id: i64,
        reply: &Reply,
        draft: Option<&Draft>,
    ) -> rusqlite::Result<Option<i64>> {
        let tx = self.db.transaction()?;
        let run_id = draft
            .map(|draft| Self::insert_draft(&tx, draft))
            .transpose()?
            .map(|(id, _)| id);
        if let Some(run_id) = run_id {
            let autonomy = draft
                .and_then(|d| {
                    tx.query_row(
                        "SELECT autonomy FROM workspace_policies WHERE workspace = ?1",
                        [&d.workspace],
                        |row| row.get::<_, String>(0),
                    )
                    .ok()
                })
                .map(|raw| AutonomyLevel::parse(&raw))
                .unwrap_or(AutonomyLevel::Balanced);
            Self::queue_draft_by_policy(&tx, run_id, autonomy)?;
        }
        tx.execute(
            "UPDATE agent_turns SET state = 'ready', reply = ?2, run_id = ?3, reply_options = ?4 WHERE id = ?1",
            params![id, reply.reply, run_id, encode(&reply.suggestions)?],
        )?;
        tx.commit()?;
        Ok(run_id)
    }

    pub(super) fn fail_turn(&mut self, id: i64, error: &str) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE agent_turns SET state = 'failed', error = ?2 WHERE id = ?1 AND state = 'planning'",
            params![id, error],
        )?;
        Ok(())
    }
}

fn read_turn(row: &rusqlite::Row<'_>) -> rusqlite::Result<Turn> {
    Ok(Turn {
        id: row.get(0)?,
        message: row.get(1)?,
        state: row.get(2)?,
        reply: row.get(3)?,
        run_id: row.get(4)?,
        error: row.get(5)?,
        suggestions: decode(row, 6)?,
        delivery: row
            .get::<_, Option<String>>(7)?
            .map(|value| {
                serde_json::from_str(&value).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        7,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })
            })
            .transpose()?,
        delivery_after: row.get(8)?,
        target_task_id: row.get(9)?,
    })
}

impl Store {
    pub(super) fn chat_context(
        &self,
        chat_id: &str,
        before: i64,
    ) -> rusqlite::Result<Vec<serde_json::Value>> {
        let mut query = self.db.prepare(&format!(
            "SELECT {TURN_COLUMNS} FROM agent_turns t LEFT JOIN runs r ON r.id = t.run_id
             WHERE t.chat_id = ?1 AND t.id < ?2 AND t.state = 'ready' ORDER BY t.id DESC LIMIT 12",
        ))?;
        let turns = query
            .query_map(params![chat_id, before], read_turn)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        turns.into_iter().rev().map(|turn| {
            let run = turn.run_id.map(|id| self.read(id)).transpose()?;
            let tasks: Vec<_> = run.into_iter().flat_map(|run| run.tasks).map(|task| {
                let result = task.outcome.as_ref().and_then(Outcome::report)
                    .map(|report| report.text.chars().take(900).collect::<String>());
                serde_json::json!({ "id": task.id, "title": task.input.title, "status": task.status,
                    "access": task.input.access, "result": result })
            }).collect();
            Ok(serde_json::json!({
                "message": turn.message, "reply": turn.reply, "tasks": tasks,
                "summary": turn.delivery.map(|reply| reply.reply.chars().take(2000).collect::<String>()),
            }))
        }).collect()
    }
}

impl Message {
    pub(super) fn origin(&self) -> Origin {
        Origin::Conversation {
            session_id: self.chat_id.clone(),
        }
    }
}
