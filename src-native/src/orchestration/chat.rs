use std::{sync::Arc, time::Duration};

use serde::Deserialize;
use serde_json::json;
use super::Host;

use super::chat_store::{clip_with_ellipsis, Chat, Message, Reply, Turn};
use super::diagnostics;
use super::engine::Engine;
use super::live_reply::{ReplyStream, ReplyTarget};
use super::model::{normalize_thinking_level, Draft, TaskAccess, TaskInput};
use super::{engine, notify, string_error, worker::exchange_reply};
use crate::pi_runtime_command::Runtime;

pub(super) const CHAT_CHANGED: &str = "super-agent://chat-changed";

#[derive(Deserialize)]
#[serde(untagged)]
enum Response<T> {
    Routed { report: T },
    Failed { error: String },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Route {
    #[serde(flatten, default)]
    reply: Reply,
    #[serde(default)]
    plan: Option<Plan>,
    #[serde(default)]
    follow_up: Option<FollowUp>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FollowUp {
    #[serde(deserialize_with = "deserialize_lenient_i64")]
    task_id: i64,
    #[serde(default, deserialize_with = "deserialize_lenient_bool")]
    edit: bool,
}

#[derive(Deserialize, Default)]
struct Plan {
    #[serde(default, deserialize_with = "deserialize_null_string")]
    goal: String,
    #[serde(default)]
    tasks: Vec<PlannedTask>,
}

#[derive(Deserialize, Default)]
struct PlannedTask {
    #[serde(default, deserialize_with = "deserialize_null_string")]
    title: String,
    #[serde(default, deserialize_with = "deserialize_null_string")]
    instruction: String,
    #[serde(default, deserialize_with = "deserialize_lenient_bool")]
    edit: bool,
    #[serde(default, rename = "agentId")]
    agent_id: Option<String>,
    #[serde(default, rename = "thinkingLevel")]
    thinking_level: Option<String>,
}

fn deserialize_null_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

fn deserialize_lenient_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    Ok(match val {
        serde_json::Value::Bool(b) => b,
        serde_json::Value::String(s) => matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"),
        serde_json::Value::Number(n) => n.as_i64().is_some_and(|v| v != 0),
        _ => false,
    })
}

fn deserialize_lenient_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Number(n) => n
            .as_i64()
            .ok_or_else(|| serde::de::Error::custom("invalid taskId number")),
        serde_json::Value::String(s) => s
            .trim()
            .trim_start_matches('#')
            .parse::<i64>()
            .map_err(|_| serde::de::Error::custom("invalid taskId string")),
        _ => Err(serde::de::Error::custom("invalid taskId")),
    }
}

fn is_git_repo(workspace: &str) -> bool {
    let mut cur = Some(std::path::Path::new(workspace));
    while let Some(dir) = cur {
        if dir.join(".git").exists() {
            return true;
        }
        cur = dir.parent();
    }
    false
}

pub(crate) async fn super_agent_chats(app: Host) -> Result<Vec<Chat>, String> {
    engine(&app)
        .await?
        .access(|store| store.chats().map_err(string_error))
        .await
}

pub(crate) async fn super_agent_turns(
    app: Host,
    chat_id: String,
) -> Result<Vec<Turn>, String> {
    engine(&app)
        .await?
        .access(move |store| store.turns(&chat_id).map_err(string_error))
        .await
}

pub(crate) async fn super_agent_send(app: Host, message: Message) -> Result<(), String> {
    let message = Arc::new(message.validated()?);
    let runtime = app.runtime().clone();
    let engine = engine(&app).await?;
    let input = message.clone();
    let id = engine
        .access(move |store| store.start_turn(&input).map_err(string_error))
        .await?;
    if let Some(id) = id {
        let _ = app.emit(CHAT_CHANGED, &message.chat_id);
        tokio::spawn(process_turn(app, engine, runtime, message, id));
    }
    Ok(())
}

async fn process_turn(
    app: Host,
    engine: Arc<Engine>,
    runtime: Runtime,
    message: Arc<Message>,
    id: i64,
) {
    let mut stream = ReplyStream::new(&app, &message.chat_id, ReplyTarget::Reply { turn_id: id });
    match route(&engine, &runtime, &message, id, &mut stream).await {
        Ok(Some(run_id)) => {
            engine.wake();
            engine.cancel_changed();
            notify(&app, run_id);
        }
        Ok(None) => {}
        Err(error) => {
            if let Err(error) = engine
                .access(move |store| store.fail_turn(id, &error).map_err(string_error))
                .await
            {
                eprintln!("Piazza Super Agent turn {id}: {error}");
            }
        }
    }
    let _ = app.emit(CHAT_CHANGED, &message.chat_id);
}

async fn route(
    engine: &Arc<Engine>,
    runtime: &Runtime,
    message: &Message,
    id: i64,
    stream: &mut ReplyStream<'_>,
) -> Result<Option<i64>, String> {
    if let Some(task_id) = message.target_task_id {
        return continue_task(engine, message.origin(), id, task_id, false).await;
    }
    let _permit = engine
        .planners
        .acquire()
        .await
        .map_err(|error| error.to_string())?;
    let chat_id = message.chat_id.clone();
    let workspace = message.workspace.clone();
    let (history, active_tickets, autonomy) = engine
        .access(move |store| {
            let history = store.chat_context(&chat_id, id).map_err(string_error)?;
            let active = store.active_ticket_summaries().map_err(string_error)?;
            let policy = store.policy(&workspace).map_err(string_error)?;
            Ok((history, active, policy.autonomy))
        })
        .await?;
    let memory_ws = message.workspace.clone();
    let profiles_ws = message.workspace.clone();
    let (memory, profiles) = tokio::task::spawn_blocking(move || {
        (
            load_router_memory(&memory_ws),
            super::profiles::list_profiles(Some(&profiles_ws)),
        )
    })
    .await
    .unwrap_or_default();
    let enabled_profiles: Vec<_> = profiles.into_iter().filter(|p| p.enabled).collect();
    let mentions = super::profiles::parse_mentions(&message.text, &enabled_profiles);
    if let Some(tid) = mentions.task_id {
        if mentions.agents.is_empty() {
            if let Ok(run_id) = continue_task(engine, message.origin(), id, tid, false).await {
                return Ok(run_id);
            }
        }
    }
    let git_repo = is_git_repo(&message.workspace);
    let agents_catalog: Vec<_> = enabled_profiles
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "description": p.description,
                "access": p.access,
                "thinkingLevel": p.thinking_level,
                "autoRoute": p.auto_route,
                "allowedPaths": p.allowed_paths,
            })
        })
        .collect();
    let response: Route = request(
        runtime,
        &message.workspace,
        json!({
            "kind": "route",
            "model": message.model,
            "thinkingLevel": message.model.thinking_level,
            "message": message.text,
            "history": history,
            "activeTickets": active_tickets,
            "memory": memory,
            "autonomy": autonomy,
            "isGitRepo": git_repo,
            "agents": agents_catalog,
            "mentionedAgents": mentions.agents,
            "mentionedFiles": mentions.files,
        }),
        stream,
    )
    .await?;
    if let Some(follow_up) = response.follow_up {
        let has_plan_tasks = response
            .plan
            .as_ref()
            .is_some_and(|p| !p.tasks.is_empty());
        if !has_plan_tasks {
            if let Ok(run_id) =
                continue_task(engine, message.origin(), id, follow_up.task_id, follow_up.edit).await
            {
                return Ok(run_id);
            }
            diagnostics::record(
                "router",
                &format!("turn={id} stale-followup={}", follow_up.task_id),
                "followUp target unavailable in this conversation; falling back to reply",
            );
        }
    }
    let draft = response
        .plan
        .and_then(|plan| plan.into_draft(message, &enabled_profiles).transpose())
        .transpose()?;
    let mut reply_raw = response.reply;
    if reply_raw.reply.trim().is_empty() && draft.is_some() {
        reply_raw.reply = "已拆解并派发并行任务。".into();
    }
    let reply = reply_raw.validated()?;
    engine
        .access(move |store| {
            store
                .finish_turn(id, &reply, draft.as_ref())
                .map_err(string_error)
        })
        .await
}

async fn continue_task(
    engine: &Arc<Engine>,
    origin: super::origin::Origin,
    id: i64,
    task_id: i64,
    edit: bool,
) -> Result<Option<i64>, String> {
    engine
        .access(move |store| store.continue_turn(id, origin, task_id, edit))
        .await
        .map(Some)
}

pub(super) async fn request<T: serde::de::DeserializeOwned>(
    runtime: &Runtime,
    workspace: &str,
    payload: serde_json::Value,
    stream: &mut ReplyStream<'_>,
) -> Result<T, String> {
    let kind = payload
        .get("kind")
        .and_then(|v| v.as_str())
        .unwrap_or("route")
        .to_owned();
    let model_desc = payload
        .get("model")
        .map(|m| {
            format!(
                "{}/{}",
                m.get("provider").and_then(|v| v.as_str()).unwrap_or("?"),
                m.get("id").and_then(|v| v.as_str()).unwrap_or("?"),
            )
        })
        .unwrap_or_else(|| "unknown".into());
    let mut input = serde_json::to_vec(&payload).map_err(|error| error.to_string())?;
    input.push(b'\n');
    let mut child = runtime
        .command("orchestration-worker.mjs", workspace)?
        .spawn()
        .map_err(|error| format!("启动 Super Agent 失败：{error}"))?;
    let output = tokio::time::timeout(
        Duration::from_secs(240),
        exchange_reply(&mut child, &input, |evt| match evt {
            Some(delta) => stream.append(delta),
            None => stream.reset(),
        }),
    )
    .await
    .map_err(|_| {
        diagnostics::record(
            &kind,
            &format!("model={model_desc}"),
            "host timeout after 240s",
        );
        "主助手回复超时（超过 240 秒）".to_owned()
    })??;
    match serde_json::from_slice(&output).map_err(|parse_err| {
        let preview = String::from_utf8_lossy(&output);
        diagnostics::record(
            &kind,
            &format!("model={model_desc} invalid-frame"),
            &format!("parse_err={parse_err}\noutput={preview}"),
        );
        "Super Agent 返回了无效的回复".to_owned()
    })? {
        Response::Routed { report } => Ok(report),
        Response::Failed { error } => {
            diagnostics::record(&kind, &format!("model={model_desc} failed"), &error);
            Err(error)
        }
    }
}

fn load_router_memory(workspace: &str) -> Vec<serde_json::Value> {
    let Ok(overview) = crate::memory::list(Some(workspace)) else {
        return Vec::new();
    };
    if !overview.enabled {
        return Vec::new();
    }
    overview
        .items
        .into_iter()
        .take(8)
        .map(|item| {
            json!({
                "scope": item.scope,
                "category": item.category,
                "title": item.title,
                "summary": item.summary.chars().take(240).collect::<String>(),
            })
        })
        .collect()
}

impl Plan {
    fn into_draft(
        self,
        message: &Message,
        profiles: &[super::profiles::AgentProfile],
    ) -> Result<Option<Draft>, String> {
        let tasks: Vec<TaskInput> = self
            .tasks
            .into_iter()
            .filter_map(|task| {
                let raw_title = task
                    .title
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                let raw_instruction = task.instruction.trim().to_owned();
                if raw_title.is_empty() && raw_instruction.is_empty() {
                    return None;
                }
                let title_source = if raw_title.is_empty() {
                    raw_instruction
                        .lines()
                        .next()
                        .unwrap_or("子任务")
                        .trim()
                        .to_owned()
                } else {
                    raw_title.clone()
                };
                let title = clip_with_ellipsis(&title_source, 120);
                // If an overly verbose LLM title was clipped, keep its full text in instruction.
                let full_instruction = if raw_instruction.is_empty() {
                    title_source
                } else if raw_title.chars().count() > 120 && !raw_instruction.contains(&raw_title) {
                    format!("{raw_title}\n\n{raw_instruction}")
                } else {
                    raw_instruction
                };
                let instruction = clip_with_ellipsis(&full_instruction, 8000);
                let matched = task.agent_id.as_deref().and_then(|raw| {
                    let key = raw.trim().trim_start_matches('@').to_ascii_lowercase();
                    profiles.iter().find(|p| p.id == key && p.enabled)
                });
                let access = match matched {
                    Some(p) if p.access == TaskAccess::ReadOnly => TaskAccess::ReadOnly,
                    Some(_) if task.edit => TaskAccess::WorkspaceCopy,
                    Some(p) => p.access.clone(),
                    None if task.edit => TaskAccess::WorkspaceCopy,
                    None => TaskAccess::ReadOnly,
                };
                let thinking_level = matched
                    .and_then(|p| p.thinking_level.clone())
                    .or_else(|| {
                        task.thinking_level
                            .as_deref()
                            .and_then(normalize_thinking_level)
                    });
                Some(TaskInput {
                    title,
                    instruction,
                    access,
                    agent_id: matched.map(|p| p.id.clone()),
                    thinking_level,
                })
            })
            .take(8)
            .collect();
        if tasks.is_empty() {
            return Ok(None);
        }
        let goal_raw = self.goal.split_whitespace().collect::<Vec<_>>().join(" ");
        let goal_source = if goal_raw.is_empty() {
            message.text.split_whitespace().collect::<Vec<_>>().join(" ")
        } else {
            goal_raw
        };
        let goal = clip_with_ellipsis(&goal_source, 240);
        Draft {
            request_id: format!("chat:{}", message.request_id),
            origin: message.origin(),
            workspace: message.workspace.clone(),
            model: message.model.clone(),
            goal,
            tasks,
        }
        .validated()
        .map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchestration::{
        model::{ModelRef, Outcome},
        origin::Origin,
        store::Store,
        tests::draft,
    };

    #[test]
    fn conversation_plan_is_visible_in_both_views_and_queues_read_only_tasks() {
        let root = tempfile::tempdir().unwrap();
        let workspace = root.path().to_str().unwrap().to_owned();
        let mut store = Store::open(&root.path().join("store")).unwrap();
        let message = Message {
            chat_id: "chat".into(),
            request_id: "request".into(),
            workspace,
            text: "Inspect project".into(),
            model: ModelRef {
                provider: "fixture".into(),
                id: "fixture".into(),
                thinking_level: None,
            },
            target_task_id: None,
        }
        .validated()
        .unwrap();
        let id = store.start_turn(&message).unwrap().unwrap();
        assert_eq!(store.start_turn(&message).unwrap(), None);
        assert!(store.claim().unwrap().is_none());
        let draft = Plan {
            goal: "Inspect project".into(),
            tasks: vec![PlannedTask {
                title: "Files".into(),
                instruction: "List files".into(),
                edit: false,
                agent_id: None,
                thinking_level: Some("medium".into()),
            }],
        }
        .into_draft(&message, &[])
        .unwrap()
        .unwrap();
        let run = store
            .finish_turn(
                id,
                &Reply {
                    reply: "I will read the project".into(),
                    suggestions: vec![],
                },
                Some(&draft),
            )
            .unwrap()
            .unwrap();
        assert_eq!(store.turns("chat").unwrap()[0].run_id, Some(run));
        assert_eq!(store.list(message.origin()).unwrap(), [run]);
        assert_eq!(
            store
                .list(Origin::Workspace {
                    path: message.workspace.clone()
                })
                .unwrap(),
            [run]
        );
        let claim = store.claim().unwrap().unwrap();
        assert_eq!(claim.run_id, run);
        assert!(store.claim_delivery(run).unwrap().is_none());
        assert_eq!(
            store.chat_context("chat", id + 1).unwrap()[0]["tasks"][0]["status"],
            "running"
        );
        assert!(store.chat_context("other", id + 1).unwrap().is_empty());
        store
            .finish(
                &claim,
                &Outcome::Failed {
                    error: "temporary".into(),
                },
            )
            .unwrap();
        let (_, _, snapshot) = store.claim_delivery(run).unwrap().unwrap();
        assert!(store.claim_delivery(run).unwrap().is_none());
        store.retry(run, claim.task_id, claim.attempt).unwrap();
        let reply = Reply {
            reply: "Delivered once".into(),
            suggestions: vec![],
        };
        assert!(!store
            .finish_delivery(run, snapshot.revision, &reply)
            .unwrap());
        let retry = store.claim().unwrap().unwrap();
        store
            .finish(
                &retry,
                &Outcome::Succeeded {
                    report: super::super::model::Report {
                        text: "Fixture".into(),
                        session_path: None,
                        ..Default::default()
                    },
                },
            )
            .unwrap();
        let (_, _, finished) = store.claim_delivery(run).unwrap().unwrap();
        let later = Message {
            request_id: "follow-up".into(),
            ..message
        };
        let later_id = store.start_turn(&later).unwrap().unwrap();
        assert!(store
            .finish_delivery(run, finished.revision, &reply)
            .unwrap());
        assert!(!store
            .finish_delivery(run, finished.revision, &reply)
            .unwrap());
        assert!(store.claim_delivery(run).unwrap().is_none());
        let turns = store.turns("chat").unwrap();
        assert_eq!(turns[0].delivery_after, Some(later_id));
        assert_eq!(turns[0].delivery.as_ref().unwrap().reply, "Delivered once");
    }

    #[test]
    fn migrates_existing_runs_and_recovers_unfinished_planning() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path();
        let db = rusqlite::Connection::open(path.join("tasks.sqlite3")).unwrap();
        db.execute_batch(include_str!("schema.sql")).unwrap();
        let input = draft(path, "previous").validated().unwrap();
        db.execute(
            "INSERT INTO runs (id, origin, request_id, workspace, goal, model) VALUES (41, ?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![serde_json::to_string(&input.origin).unwrap(), input.request_id, input.workspace, input.goal, serde_json::to_string(&input.model).unwrap()],
        ).unwrap();
        drop(db);
        let mut store = Store::open(path).unwrap();
        assert_eq!(store.read(41).unwrap().id, 41);
        let message = Message {
            chat_id: "chat".into(),
            request_id: "pending".into(),
            workspace: input.workspace,
            text: "Pending".into(),
            model: input.model,
            target_task_id: None,
        };
        assert!(store.start_turn(&message).unwrap().is_some());
        drop(store);
        let mut reopened = Store::open(path).unwrap();
        assert_eq!(reopened.turns("chat").unwrap()[0].state, "failed");
        assert!(reopened
            .start_turn(&Message {
                request_id: "retry".into(),
                ..message
            })
            .unwrap()
            .is_some());
    }

    #[test]
    fn a_late_follow_up_reopens_the_same_task_with_its_mailbox() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("store");
        let mut store = Store::open(&path).unwrap();
        let original = draft(root.path(), "original").validated().unwrap();
        let Origin::Conversation { session_id } = original.origin.clone() else {
            panic!("fixture origin")
        };
        let message = Message {
            chat_id: session_id,
            request_id: "chat-start".into(),
            workspace: original.workspace.clone(),
            text: "Inspect Windows behavior".into(),
            model: original.model.clone(),
            target_task_id: None,
        };
        let reply = Reply {
            reply: "I will inspect it".into(),
            suggestions: vec![],
        };
        let turn = store.start_turn(&message).unwrap().unwrap();
        let run = store
            .finish_turn(turn, &reply, Some(&original))
            .unwrap()
            .unwrap();
        let running = store.claim().unwrap().unwrap();
        let follow_up = Message {
            request_id: "more-detail".into(),
            text: "Now repair it in the isolated copy".into(),
            target_task_id: Some(running.task_id),
            ..message
        };
        let next = store.start_turn(&follow_up).unwrap().unwrap();
        assert!(store
            .continue_turn(
                next,
                Origin::Conversation {
                    session_id: "other".into()
                },
                running.task_id,
                true
            )
            .is_err());
        assert_eq!(
            store
                .continue_turn(next, original.origin, running.task_id, true)
                .unwrap(),
            run
        );
        let mail = store.inputs_after(running.task_id, 0).unwrap();
        assert_eq!(mail[0].text, follow_up.text);
        store
            .finish(
                &running,
                &Outcome::Succeeded {
                    report: super::super::model::Report {
                        input_cursor: mail[0].id,
                        ..Default::default()
                    },
                },
            )
            .unwrap();
        assert!(store.claim_delivery(run).unwrap().is_none());
        drop(store);
        let mut store = Store::open(&path).unwrap();
        let continued = store.claim().unwrap().unwrap();
        assert_eq!(continued.task_id, running.task_id);
        assert_eq!(continued.input.access, TaskAccess::WorkspaceCopy);
        assert_eq!(continued.input_cursor, 0);
        assert_eq!(
            store.inputs_after(continued.task_id, 0).unwrap()[0].id,
            mail[0].id
        );
        store
            .finish(
                &continued,
                &Outcome::Succeeded {
                    report: super::super::model::Report {
                        input_cursor: mail[0].id,
                        ..Default::default()
                    },
                },
            )
            .unwrap();
        assert!(store.claim_delivery(run).unwrap().is_some());
    }

    #[test]
    fn verbose_llm_plan_titles_goals_and_empty_tasks_never_block_turn() {
        let root = tempfile::tempdir().unwrap();
        let workspace = root.path().to_str().unwrap().to_owned();
        let message = Message {
            chat_id: "chat".into(),
            request_id: "verbose-req".into(),
            workspace,
            text: "清理指定目录并输出完整清单".into(),
            model: ModelRef {
                provider: "fixture".into(),
                id: "fixture".into(),
                thinking_level: None,
            },
            target_task_id: None,
        }
        .validated()
        .unwrap();

        let long_title = "排查并整理 AyuGram Desktop 中的冗余安装包与视频文件清单".repeat(5);
        assert!(long_title.chars().count() > 120);
        let long_goal = "全面分析目录占用".repeat(40);
        assert!(long_goal.chars().count() > 240);

        let draft = Plan {
            goal: long_goal,
            tasks: vec![PlannedTask {
                title: long_title.clone(),
                instruction: "只读核对路径与体积".into(),
                edit: false,
                agent_id: None,
                thinking_level: Some("low".into()),
            }],
        }
        .into_draft(&message, &[])
        .unwrap()
        .unwrap();

        assert!(draft.goal.chars().count() <= 240);
        assert!(draft.tasks[0].title.chars().count() <= 120);
        assert!(draft.tasks[0].instruction.contains(&long_title));

        let empty_draft = Plan {
            goal: "ignored".into(),
            tasks: vec![],
        }
        .into_draft(&message, &[])
        .unwrap();
        assert!(empty_draft.is_none());

        let long_reply = Reply {
            reply: "表".repeat(12_000),
            suggestions: vec![],
        }
        .validated()
        .unwrap();
        assert_eq!(long_reply.reply.chars().count(), 12_000);
    }

    #[test]
    fn route_deserializes_quirky_llm_json_and_enforces_safe_bounds() {
        // 1. Missing goal, null reply, malformed suggestions, string edit, > 8 tasks, empty task, > 8000 instruction
        let quirky = serde_json::json!({
            "reply": null,
            "suggestions": [
                {"label": "这是一个特别特别特别特别特别特别特别特别特别特别长的建议按钮标题超过四十个字符", "prompt": "继续执行"},
                {"label": "缺少prompt"},
                null,
                {"label": "二", "prompt": "第二条"},
                {"label": "三", "prompt": "第三条"},
                {"label": "四", "prompt": "第四条会被截断"}
            ],
            "plan": {
                "tasks": [
                    {"title": "", "instruction": ""},
                    {"title": "有效任务 1", "instruction": "a".repeat(9500), "edit": "true", "agentId": "nonexistent", "thinkingLevel": "EXPERT"},
                    {"title": "", "instruction": "第一行标题\n第二行详情", "edit": false},
                    {"title": "任务 3", "instruction": "细节 3"},
                    {"title": "任务 4", "instruction": "细节 4"},
                    {"title": "任务 5", "instruction": "细节 5"},
                    {"title": "任务 6", "instruction": "细节 6"},
                    {"title": "任务 7", "instruction": "细节 7"},
                    {"title": "任务 8", "instruction": "细节 8"},
                    {"title": "任务 9 超出上限应截断", "instruction": "细节 9"}
                ]
            }
        });
        let parsed: Route = serde_json::from_value(quirky).unwrap();
        let root = tempfile::tempdir().unwrap();
        let ws = root.path().to_str().unwrap().to_owned();
        let msg = Message {
            chat_id: "c1".into(),
            request_id: "r1".into(),
            workspace: ws.clone(),
            text: "用户粘贴了超长日志：".to_owned() + &"x".repeat(10_000),
            model: ModelRef {
                provider: "fixture".into(),
                id: "fixture".into(),
                thinking_level: None,
            },
            target_task_id: None,
        }
        .validated()
        .unwrap();
        let draft = parsed.plan.unwrap().into_draft(&msg, &[]).unwrap().unwrap();
        assert_eq!(draft.tasks.len(), 8);
        assert_eq!(draft.tasks[0].access, TaskAccess::WorkspaceCopy);
        assert_eq!(draft.tasks[0].instruction.chars().count(), 8000);
        assert_eq!(draft.tasks[0].agent_id, None);
        assert_eq!(draft.tasks[0].thinking_level, None);
        assert_eq!(draft.tasks[1].title, "第一行标题");
        assert!(draft.goal.chars().count() <= 240);

        let mut reply = parsed.reply;
        reply.reply = "答".repeat(35_000);
        let validated_reply = reply.validated().unwrap();
        assert_eq!(validated_reply.reply.chars().count(), 32_000);
        assert_eq!(validated_reply.suggestions.len(), 3);
        assert!(validated_reply.suggestions[0].label.chars().count() <= 40);

        // 2. String taskId with `#` prefix in followUp
        let fu: Route = serde_json::from_value(serde_json::json!({
            "reply": "继续处理",
            "followUp": {"taskId": "#42", "edit": "false"}
        }))
        .unwrap();
        assert_eq!(fu.follow_up.as_ref().unwrap().task_id, 42);
        assert!(!fu.follow_up.as_ref().unwrap().edit);

        // 3. Git repo detection
        assert!(!is_git_repo(&ws));
        std::fs::create_dir_all(root.path().join(".git")).unwrap();
        let nested = root.path().join("sub").join("deep");
        std::fs::create_dir_all(&nested).unwrap();
        assert!(is_git_repo(nested.to_str().unwrap()));
    }
}
