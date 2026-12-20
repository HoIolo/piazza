pub(crate) mod artifact;
pub(crate) mod chat;
pub(crate) mod chat_store;
mod delivery;
mod diagnostics;
pub(crate) mod domain;
mod engine;
mod host;
pub(crate) use host::Host;
pub(crate) mod live_reply;
pub(crate) mod local_test;
pub(crate) mod model;
pub(crate) mod origin;
mod outbox;
pub(crate) mod profiles;
mod queue;
#[cfg(test)]
mod scheduler_tests;
pub(crate) mod sources;
mod store;
mod subscriptions;
#[cfg(test)]
mod tests;
mod watchdog;
mod worker;

use std::sync::Arc;

use domain::{ActiveTicketSummary, AttentionItem, SourceInput, SourceRecord, WorkspacePolicy};
use engine::Engine;
use model::{Draft, RunSnapshot};
use origin::Origin;
use store::Store;

const CHANGED: &str = "orchestration://changed";

async fn engine(app: &Host) -> Result<Arc<Engine>, String> {
    let engine = app
        .state()
        .get_or_try_init(|| async {
            let path = crate::data_dir::data_root()?.join("orchestration");
            let runtime = app.runtime().clone();
            let store = tokio::task::spawn_blocking(move || Store::open(&path))
                .await
                .map_err(|error| error.to_string())??;
            let engine = Arc::new(Engine::new(store));
            let notify_app = app.clone();
            tokio::spawn(engine.clone().serve(
                worker::PiExecutor(runtime),
                move |id| {
                    notify(&notify_app, id);
                },
            ));
            tokio::spawn(watchdog::serve(app.clone(), engine.clone()));
            tokio::spawn(outbox::serve(app.clone(), engine.clone()));
            tokio::spawn(sources::serve(app.clone(), engine.clone()));
            Ok::<_, String>(engine)
        })
        .await?;
    Ok(engine.clone())
}

pub(crate) fn start(app: Host) {
    tokio::spawn(async move {
        match engine(&app).await {
            Ok(engine) => delivery::resume(&app, &engine).await,
            Err(error) => eprintln!("Piazza orchestration startup: {error}"),
        }
    });
}

pub(crate) async fn orchestration_create(
    app: Host,
    draft: Draft,
) -> Result<RunSnapshot, String> {
    let engine = engine(&app).await?;
    let run = engine
        .access(move |store| store.create(draft.validated()?))
        .await?;
    notify(&app, run.id);
    Ok(run)
}

pub(crate) async fn orchestration_list(
    app: Host,
    origin: Option<Origin>,
) -> Result<Vec<i64>, String> {
    let origin = origin.map(Origin::validated).transpose()?;
    engine(&app)
        .await?
        .access(move |store| {
            match origin {
                Some(origin) => store.list(origin),
                None => store.list_all(),
            }
            .map_err(string_error)
        })
        .await
}

pub(crate) async fn orchestration_has_active_tasks(app: Host) -> Result<bool, String> {
    engine(&app)
        .await?
        .access(|store| store.has_active_tasks().map_err(string_error))
        .await
}

pub(crate) async fn orchestration_read(app: Host, run_id: i64) -> Result<RunSnapshot, String> {
    engine(&app)
        .await?
        .access(move |store| store.read(run_id).map_err(string_error))
        .await
}

pub(crate) async fn orchestration_approve(
    app: Host,
    run_id: i64,
) -> Result<RunSnapshot, String> {
    let engine = engine(&app).await?;
    let run = engine
        .access(move |store| store.approve(run_id).map_err(string_error))
        .await?;
    engine.wake();
    notify(&app, run_id);
    Ok(run)
}

pub(crate) async fn orchestration_approve_task(
    app: Host,
    run_id: i64,
    task_id: i64,
) -> Result<RunSnapshot, String> {
    let engine = engine(&app).await?;
    let run = engine
        .access(move |store| store.approve_task(run_id, task_id))
        .await?;
    engine.wake();
    notify(&app, run_id);
    Ok(run)
}

pub(crate) async fn orchestration_answer_task(
    app: Host,
    run_id: i64,
    task_id: i64,
    answer: String,
) -> Result<RunSnapshot, String> {
    let engine = engine(&app).await?;
    let run = engine
        .access(move |store| store.answer_task(run_id, task_id, &answer))
        .await?;
    engine.wake();
    engine.cancel_changed();
    notify(&app, run_id);
    Ok(run)
}

pub(crate) async fn orchestration_accept_review(
    app: Host,
    run_id: i64,
    task_id: i64,
) -> Result<RunSnapshot, String> {
    let engine = engine(&app).await?;
    let run = engine
        .access(move |store| store.accept_review_task(run_id, task_id, None))
        .await?;
    notify(&app, run_id);
    Ok(run)
}

pub(crate) async fn orchestration_cancel(
    app: Host,
    run_id: i64,
    task_id: i64,
) -> Result<RunSnapshot, String> {
    let engine = engine(&app).await?;
    let run = engine
        .access(move |store| store.cancel(run_id, task_id).map_err(string_error))
        .await?;
    engine.cancel_changed();
    notify(&app, run_id);
    Ok(run)
}

pub(crate) async fn orchestration_retry(
    app: Host,
    run_id: i64,
    task_id: i64,
    attempt: i64,
) -> Result<RunSnapshot, String> {
    let engine = engine(&app).await?;
    let run = engine
        .access(move |store| store.retry(run_id, task_id, attempt).map_err(string_error))
        .await?;
    engine.wake();
    notify(&app, run_id);
    Ok(run)
}

pub(crate) async fn orchestration_attention(app: Host) -> Result<Vec<AttentionItem>, String> {
    engine(&app)
        .await?
        .access(|store| store.attention_items().map_err(string_error))
        .await
}

pub(crate) async fn orchestration_active_tickets(
    app: Host,
) -> Result<Vec<ActiveTicketSummary>, String> {
    engine(&app)
        .await?
        .access(|store| store.active_ticket_summaries().map_err(string_error))
        .await
}

pub(crate) async fn orchestration_get_policy(
    app: Host,
    workspace: String,
) -> Result<WorkspacePolicy, String> {
    let ws = origin::workspace_path(&workspace)?;
    engine(&app)
        .await?
        .access(move |store| store.policy(&ws).map_err(string_error))
        .await
}

pub(crate) async fn orchestration_set_policy(
    app: Host,
    mut policy: WorkspacePolicy,
) -> Result<WorkspacePolicy, String> {
    policy.workspace = origin::workspace_path(&policy.workspace)?;
    let engine = engine(&app).await?;
    let updated = engine
        .access(move |store| store.set_policy(&policy).map_err(string_error))
        .await?;
    let _ = app.emit(CHANGED, 0);
    Ok(updated)
}

pub(crate) async fn orchestration_list_sources(
    app: Host,
    workspace: Option<String>,
) -> Result<Vec<SourceRecord>, String> {
    let ws = workspace
        .filter(|s| !s.trim().is_empty())
        .map(|s| origin::workspace_path(&s))
        .transpose()?;
    engine(&app)
        .await?
        .access(move |store| store.list_sources(ws.as_deref()).map_err(string_error))
        .await
}

pub(crate) async fn orchestration_upsert_source(
    app: Host,
    input: SourceInput,
) -> Result<SourceRecord, String> {
    let engine = engine(&app).await?;
    let saved = engine
        .access(move |store| store.upsert_source(input))
        .await?;
    let _ = app.emit(CHANGED, 0);
    Ok(saved)
}

pub(crate) async fn orchestration_delete_source(app: Host, id: i64) -> Result<(), String> {
    let engine = engine(&app).await?;
    engine
        .access(move |store| store.delete_source(id).map_err(string_error))
        .await?;
    let _ = app.emit(CHANGED, 0);
    Ok(())
}

pub(crate) async fn orchestration_list_profiles(
    workspace: Option<String>,
) -> Result<Vec<profiles::AgentProfile>, String> {
    let ws = workspace
        .filter(|s| !s.trim().is_empty())
        .map(|s| origin::workspace_path(&s))
        .transpose()?;
    tokio::task::spawn_blocking(move || profiles::list_profiles(ws.as_deref()))
        .await
        .map_err(|e| e.to_string())
}

pub(crate) async fn orchestration_save_profile(
    app: Host,
    workspace: Option<String>,
    input: profiles::AgentProfileInput,
) -> Result<profiles::AgentProfile, String> {
    let ws = workspace
        .filter(|s| !s.trim().is_empty())
        .map(|s| origin::workspace_path(&s))
        .transpose()?;
    let saved = tokio::task::spawn_blocking(move || profiles::save_profile(ws.as_deref(), input))
        .await
        .map_err(|e| e.to_string())??;
    let _ = app.emit(CHANGED, 0);
    Ok(saved)
}

pub(crate) async fn orchestration_delete_profile(
    app: Host,
    workspace: Option<String>,
    scope: String,
    id: String,
) -> Result<(), String> {
    let ws = workspace
        .filter(|s| !s.trim().is_empty())
        .map(|s| origin::workspace_path(&s))
        .transpose()?;
    tokio::task::spawn_blocking(move || profiles::delete_profile(ws.as_deref(), &scope, &id))
        .await
        .map_err(|e| e.to_string())??;
    let _ = app.emit(CHANGED, 0);
    Ok(())
}

fn string_error(error: rusqlite::Error) -> String {
    error.to_string()
}

fn notify(app: &Host, run_id: i64) {
    let _ = app.emit(CHANGED, run_id);
    delivery::schedule(app.clone(), run_id);
}
