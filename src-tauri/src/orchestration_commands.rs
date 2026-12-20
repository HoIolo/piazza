use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};
use crate::orchestration::{
    self, Host, artifact, chat,
    chat_store::{Chat, Message, Turn},
    domain::{
        ActiveTicketSummary, AttentionItem, PatchApplyResult, SourceInput, SourceRecord,
        WorkspacePolicy,
    },
    live_reply::{self, LiveReply},
    local_test,
    model::{Draft, RunSnapshot},
    origin::Origin,
};
use crate::pi_process::Runtime;

#[derive(Default)]
pub(crate) struct State(Mutex<Option<Host>>);

fn host(app: &AppHandle) -> Result<Host, String> {
    let state = app.state::<State>();
    let mut host = state.0.lock().map_err(|error| error.to_string())?;
    if let Some(host) = host.as_ref() {
        return Ok(host.clone());
    }
    let events = app.clone();
    let created = Host::new(Runtime::from_app(app)?, move |event, payload| {
        let _ = events.emit(event, payload);
    });
    *host = Some(created.clone());
    Ok(created)
}

pub(crate) fn start(app: &AppHandle) {
    match host(app) {
        Ok(host) => {
            tauri::async_runtime::spawn(async move { orchestration::start(host); });
        }
        Err(error) => eprintln!("Piazza orchestration startup: {error}"),
    }
}

#[tauri::command]
pub(crate) async fn orchestration_create(app: AppHandle, draft: Draft) -> Result<RunSnapshot, String> {
    orchestration::orchestration_create(host(&app)?, draft).await
}
#[tauri::command]
pub(crate) async fn orchestration_list(app: AppHandle, origin: Option<Origin>) -> Result<Vec<i64>, String> {
    orchestration::orchestration_list(host(&app)?, origin).await
}
#[tauri::command]
pub(crate) async fn orchestration_has_active_tasks(app: AppHandle) -> Result<bool, String> {
    orchestration::orchestration_has_active_tasks(host(&app)?).await
}
#[tauri::command]
pub(crate) async fn orchestration_read(app: AppHandle, run_id: i64) -> Result<RunSnapshot, String> {
    orchestration::orchestration_read(host(&app)?, run_id).await
}
#[tauri::command]
pub(crate) async fn orchestration_approve(app: AppHandle, run_id: i64) -> Result<RunSnapshot, String> {
    orchestration::orchestration_approve(host(&app)?, run_id).await
}
#[tauri::command]
pub(crate) async fn orchestration_cancel(app: AppHandle, run_id: i64, task_id: i64) -> Result<RunSnapshot, String> {
    orchestration::orchestration_cancel(host(&app)?, run_id, task_id).await
}
#[tauri::command]
pub(crate) async fn orchestration_retry(app: AppHandle, run_id: i64, task_id: i64, attempt: i64) -> Result<RunSnapshot, String> {
    orchestration::orchestration_retry(host(&app)?, run_id, task_id, attempt).await
}
#[tauri::command]
pub(crate) async fn orchestration_patch(app: AppHandle, run_id: i64, task_id: i64, attempt: i64) -> Result<String, String> {
    artifact::orchestration_patch(host(&app)?, run_id, task_id, attempt).await
}
#[tauri::command]
pub(crate) async fn orchestration_approve_local_test(app: AppHandle, run_id: i64, task_id: i64, attempt: i64) -> Result<RunSnapshot, String> {
    local_test::orchestration_approve_local_test(host(&app)?, run_id, task_id, attempt).await
}
#[tauri::command]
pub(crate) async fn super_agent_chats(app: AppHandle) -> Result<Vec<Chat>, String> {
    chat::super_agent_chats(host(&app)?).await
}
#[tauri::command]
pub(crate) async fn super_agent_turns(app: AppHandle, chat_id: String) -> Result<Vec<Turn>, String> {
    chat::super_agent_turns(host(&app)?, chat_id).await
}
#[tauri::command]
pub(crate) async fn super_agent_send(app: AppHandle, message: Message) -> Result<(), String> {
    chat::super_agent_send(host(&app)?, message).await
}
#[tauri::command]
pub(crate) fn super_agent_live_replies(app: AppHandle, chat_id: String) -> Result<Vec<LiveReply>, String> {
    live_reply::super_agent_live_replies(&host(&app)?, chat_id)
}
#[tauri::command]
pub(crate) async fn orchestration_attention(app: AppHandle) -> Result<Vec<AttentionItem>, String> {
    orchestration::orchestration_attention(host(&app)?).await
}
#[tauri::command]
pub(crate) async fn orchestration_active_tickets(app: AppHandle) -> Result<Vec<ActiveTicketSummary>, String> {
    orchestration::orchestration_active_tickets(host(&app)?).await
}
#[tauri::command]
pub(crate) async fn orchestration_approve_task(app: AppHandle, run_id: i64, task_id: i64) -> Result<RunSnapshot, String> {
    orchestration::orchestration_approve_task(host(&app)?, run_id, task_id).await
}
#[tauri::command]
pub(crate) async fn orchestration_answer_task(app: AppHandle, run_id: i64, task_id: i64, answer: String) -> Result<RunSnapshot, String> {
    orchestration::orchestration_answer_task(host(&app)?, run_id, task_id, answer).await
}
#[tauri::command]
pub(crate) async fn orchestration_accept_review(app: AppHandle, run_id: i64, task_id: i64) -> Result<RunSnapshot, String> {
    orchestration::orchestration_accept_review(host(&app)?, run_id, task_id).await
}
#[tauri::command]
pub(crate) async fn orchestration_apply_patch(app: AppHandle, run_id: i64, task_id: i64, attempt: i64) -> Result<PatchApplyResult, String> {
    artifact::orchestration_apply_patch(host(&app)?, run_id, task_id, attempt).await
}
#[tauri::command]
pub(crate) async fn orchestration_create_branch(app: AppHandle, run_id: i64, task_id: i64, attempt: i64) -> Result<PatchApplyResult, String> {
    artifact::orchestration_create_branch(host(&app)?, run_id, task_id, attempt).await
}
#[tauri::command]
pub(crate) async fn orchestration_get_policy(app: AppHandle, workspace: String) -> Result<WorkspacePolicy, String> {
    orchestration::orchestration_get_policy(host(&app)?, workspace).await
}
#[tauri::command]
pub(crate) async fn orchestration_set_policy(app: AppHandle, policy: WorkspacePolicy) -> Result<WorkspacePolicy, String> {
    orchestration::orchestration_set_policy(host(&app)?, policy).await
}
#[tauri::command]
pub(crate) async fn orchestration_list_sources(app: AppHandle, workspace: Option<String>) -> Result<Vec<SourceRecord>, String> {
    orchestration::orchestration_list_sources(host(&app)?, workspace).await
}
#[tauri::command]
pub(crate) async fn orchestration_upsert_source(app: AppHandle, input: SourceInput) -> Result<SourceRecord, String> {
    orchestration::orchestration_upsert_source(host(&app)?, input).await
}
#[tauri::command]
pub(crate) async fn orchestration_delete_source(app: AppHandle, id: i64) -> Result<(), String> {
    orchestration::orchestration_delete_source(host(&app)?, id).await
}
#[tauri::command]
pub(crate) async fn orchestration_list_profiles(
    workspace: Option<String>,
) -> Result<Vec<orchestration::profiles::AgentProfile>, String> {
    orchestration::orchestration_list_profiles(workspace).await
}
#[tauri::command]
pub(crate) async fn orchestration_save_profile(
    app: AppHandle,
    workspace: Option<String>,
    input: orchestration::profiles::AgentProfileInput,
) -> Result<orchestration::profiles::AgentProfile, String> {
    orchestration::orchestration_save_profile(host(&app)?, workspace, input).await
}
#[tauri::command]
pub(crate) async fn orchestration_delete_profile(
    app: AppHandle,
    workspace: Option<String>,
    scope: String,
    id: String,
) -> Result<(), String> {
    orchestration::orchestration_delete_profile(host(&app)?, workspace, scope, id).await
}
