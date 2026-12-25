use std::time::Duration;
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

use tokio::sync::{watch, Notify, Semaphore};
use tokio::task::JoinSet;

use super::domain::TaskProgress;
use super::model::{Claim, Outcome, TaskInputMessage};
use super::store::Store;

const MAX_WORKERS: usize = 3;
const RETRY_DELAY: Duration = Duration::from_secs(1);
pub(super) type Cancellation = Pin<Box<dyn Future<Output = Result<(), String>> + Send>>;

pub(super) struct TaskFeed {
    task_id: i64,
    attempt: i64,
    engine: Arc<Engine>,
    changed: watch::Receiver<()>,
    notify: Arc<dyn Fn(i64) + Send + Sync>,
}

impl TaskFeed {
    pub(super) async fn current(&self, after: i64) -> Result<Vec<TaskInputMessage>, String> {
        let id = self.task_id;
        self.engine
            .access(move |store| store.inputs_after(id, after).map_err(super::string_error))
            .await
    }

    pub(super) async fn next(&mut self, after: i64) -> Result<Vec<TaskInputMessage>, String> {
        loop {
            let inputs = self.current(after).await?;
            if !inputs.is_empty() {
                return Ok(inputs);
            }
            self.changed
                .changed()
                .await
                .map_err(|error| error.to_string())?;
        }
    }

    pub(super) async fn report_progress(&self, progress: TaskProgress) {
        let task_id = self.task_id;
        let attempt = self.attempt;
        if let Ok(Some(run_id)) = self
            .engine
            .access(move |store| {
                store
                    .set_progress(task_id, attempt, &progress)
                    .map_err(super::string_error)
            })
            .await
        {
            (self.notify)(run_id);
        }
    }
}

pub(super) trait Executor: Send + Sync + 'static {
    fn run(
        &self,
        claim: Arc<Claim>,
        cancellation: Cancellation,
        feed: TaskFeed,
    ) -> impl Future<Output = Outcome> + Send;
}

pub(super) struct Engine {
    store: Mutex<Store>,
    pub(super) planners: Semaphore,
    pub(super) deliveries: Semaphore,
    wake: Notify,
    cancellation: watch::Sender<()>,
}

impl Engine {
    pub(super) fn new(store: Store) -> Self {
        Self {
            store: Mutex::new(store),
            planners: Semaphore::new(2),
            deliveries: Semaphore::new(2),
            wake: Notify::new(),
            cancellation: watch::channel(()).0,
        }
    }

    pub(super) async fn access<T: Send + 'static>(
        self: &Arc<Self>,
        operation: impl FnOnce(&mut Store) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let engine = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut store = engine.store.lock().map_err(|_| "编排存储不可用")?;
            operation(&mut store)
        })
        .await
        .map_err(|error| error.to_string())?
    }

    pub(super) fn wake(&self) {
        self.wake.notify_one();
    }

    pub(super) fn cancel_changed(&self) {
        self.cancellation.send_replace(());
    }

    pub(super) async fn serve(
        self: Arc<Self>,
        executor: impl Executor,
        notify: impl Fn(i64) + Clone + Send + Sync + 'static,
    ) {
        let executor = Arc::new(executor);
        let mut running = JoinSet::new();
        loop {
            if running.len() < MAX_WORKERS {
                match self
                    .access(|store| store.claim().map_err(|error| error.to_string()))
                    .await
                {
                    Ok(Some(claim)) => {
                        notify(claim.run_id);
                        running.spawn(self.clone().execute(
                            executor.clone(),
                            notify.clone(),
                            claim,
                        ));
                        continue;
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("Piazza orchestration claim: {error}");
                        tokio::time::sleep(RETRY_DELAY).await;
                        continue;
                    }
                }
            }
            tokio::select! {
                () = self.wake.notified() => {}
                result = running.join_next(), if !running.is_empty() => {
                    if let Some(Err(error)) = result {
                        eprintln!("Piazza orchestration worker: {error}");
                    }
                }
            }
        }
    }

    async fn execute(
        self: Arc<Self>,
        executor: Arc<impl Executor>,
        notify: impl Fn(i64) + Clone + Send + Sync + 'static,
        claim: Claim,
    ) {
        let claim = Arc::new(claim);
        let cancellation = Box::pin(self.clone().wait_for_cancel(claim.clone()));
        let notify_cb: Arc<dyn Fn(i64) + Send + Sync> = Arc::new(notify.clone());
        let feed = TaskFeed {
            task_id: claim.task_id,
            attempt: claim.attempt,
            engine: self.clone(),
            changed: self.cancellation.subscribe(),
            notify: notify_cb,
        };
        let outcome = Arc::new(executor.run(claim.clone(), cancellation, feed).await);
        loop {
            let attempt = claim.clone();
            let result = outcome.clone();
            let stored = self
                .access(move |store| {
                    store
                        .finish(&attempt, &result)
                        .map_err(|error| error.to_string())
                })
                .await;
            match stored {
                Ok(()) => {
                    notify(claim.run_id);
                    return;
                }
                Err(error) => {
                    eprintln!("Piazza orchestration finish: {error}");
                    tokio::time::sleep(RETRY_DELAY).await;
                }
            }
        }
    }

    async fn wait_for_cancel(self: Arc<Self>, claim: Arc<Claim>) -> Result<(), String> {
        // Subscribe before the first query so a request during startup cannot be missed.
        let mut cancellation = self.cancellation.subscribe();
        loop {
            let attempt = claim.clone();
            if self
                .access(move |store| {
                    store
                        .is_cancelling(&attempt)
                        .map_err(|error| error.to_string())
                })
                .await?
            {
                return Ok(());
            }
            cancellation
                .changed()
                .await
                .map_err(|error| error.to_string())?;
        }
    }
}
