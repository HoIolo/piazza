use std::{sync::Arc, time::Duration};

use serde::Deserialize;
use serde_json::json;
use super::Host;

use super::chat_store::{Chat, Message, Reply, Turn};
use super::engine::Engine;
use super::live_reply::{ReplyStream, ReplyTarget};
use super::model::{Draft, TaskAccess, TaskInput};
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
    #[serde(flatten)]
    reply: Reply,
    plan: Option<Plan>,
    follow_up: Option<FollowUp>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FollowUp {
    task_id: i64,
    #[serde(default)]
    edit: bool,
}

#[derive(Deserialize)]
struct Plan {
    goal: String,
    tasks: Vec<PlannedTask>,
}

#[derive(Deserialize)]
struct PlannedTask {
    title: String,
    instruction: String,
    #[serde(default)]
    edit: bool,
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
    let history = engine
        .access(move |store| store.chat_context(&chat_id, id).map_err(string_error))
        .await?;
    let response: Route = request(
        runtime,
        &message.workspace,
        json!({
            "kind": "route",
            "model": message.model,
            "message": message.text,
            "history": history,
        }),
        stream,
    )
    .await?;
    if let Some(follow_up) = response.follow_up {
        if response.plan.is_some() {
            return Err("主控只能续办当前任务或创建新计划".into());
        }
        return continue_task(
            engine,
            message.origin(),
            id,
            follow_up.task_id,
            follow_up.edit,
        )
        .await;
    }
    let reply = response.reply.validated()?;
    let draft = response
        .plan
        .map(|plan| plan.into_draft(message))
        .transpose()?;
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
    let mut input = serde_json::to_vec(&payload).map_err(|error| error.to_string())?;
    input.push(b'\n');
    let mut child = runtime
        .command("orchestration-worker.mjs", workspace)?
        .spawn()
        .map_err(|error| format!("启动 Super Agent 失败：{error}"))?;
    let output = tokio::time::timeout(
        Duration::from_secs(120),
        exchange_reply(&mut child, &input, |delta| stream.append(delta)),
    )
    .await
    .map_err(|_| "主助手回复超时")??;
    match serde_json::from_slice(&output).map_err(|_| "Super Agent 返回了无效的回复")? {
        Response::Routed { report } => Ok(report),
        Response::Failed { error } => Err(error),
    }
}

impl Plan {
    fn into_draft(self, message: &Message) -> Result<Draft, String> {
        Draft {
            request_id: format!("chat:{}", message.request_id),
            origin: message.origin(),
            workspace: message.workspace.clone(),
            model: message.model.clone(),
            goal: self.goal,
            tasks: self
                .tasks
                .into_iter()
                .map(|task| TaskInput {
                    title: task.title,
                    instruction: task.instruction,
                    access: if task.edit {
                        TaskAccess::WorkspaceCopy
                    } else {
                        TaskAccess::ReadOnly
                    },
                })
                .collect(),
        }
        .validated()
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
            }],
        }
        .into_draft(&message)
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
}
