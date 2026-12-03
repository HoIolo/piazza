pub(crate) mod artifact;
pub(crate) mod chat;
pub(crate) mod chat_store;
mod delivery;
mod engine;
mod host;
pub(crate) use host::Host;
pub(crate) mod live_reply;
pub(crate) mod local_test;
pub(crate) mod model;
pub(crate) mod origin;
mod queue;
#[cfg(test)]
mod scheduler_tests;
mod store;
#[cfg(test)]
mod tests;
mod worker;

use std::sync::Arc;


use engine::Engine;
use model::{Draft, RunSnapshot};
use origin::Origin;
use store::Store;

const CHANGED: &str = "orchestration://changed";

async fn engine(app: &Host) -> Result<Arc<Engine>, String> {
    let engine = app.state()
        .get_or_try_init(|| async {
            let path = crate::data_dir::data_root()?.join("orchestration");
            let runtime = app.runtime().clone();
            let store = tokio::task::spawn_blocking(move || Store::open(&path))
                .await
                .map_err(|error| error.to_string())??;
            let engine = Arc::new(Engine::new(store));
            let app = app.clone();
            tokio::spawn(engine.clone().serve(
                worker::PiExecutor(runtime),
                move |id| {
                    notify(&app, id);
                },
            ));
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

fn string_error(error: rusqlite::Error) -> String {
    error.to_string()
}

fn notify(app: &Host, run_id: i64) {
    let _ = app.emit(CHANGED, run_id);
    delivery::schedule(app.clone(), run_id);
}
