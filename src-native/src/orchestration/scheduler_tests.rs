use std::{sync::Arc, time::Duration};

use tokio::sync::mpsc;
use tokio::time::timeout;

use super::engine::{Cancellation, Engine, Executor, TaskFeed};
use super::model::{Claim, Outcome, TaskStatus};
use super::{store::Store, tests::draft};

struct WaitingWorker(mpsc::UnboundedSender<i64>);

impl Executor for WaitingWorker {
    async fn run(&self, claim: Arc<Claim>, cancellation: Cancellation, _feed: TaskFeed) -> Outcome {
        self.0.send(claim.task_id).unwrap();
        match cancellation.await {
            Ok(()) => Outcome::Cancelled,
            Err(error) => Outcome::Failed { error },
        }
    }
}

#[tokio::test]
async fn scheduler_runs_three_workers_and_dispatches_after_cancellation() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::open(root.path()).unwrap();
    let mut input = draft(root.path(), "scheduler");
    let template = input.tasks[0].clone();
    input.tasks.resize(4, template);
    let run = store.create(input).unwrap();
    store.approve(run.id).unwrap();

    let engine = Arc::new(Engine::new(store));
    let (started, mut starts) = mpsc::unbounded_channel();
    let scheduler = tokio::spawn(engine.clone().serve(WaitingWorker(started), |_| {}));
    let result = timeout(Duration::from_secs(5), async {
        let first = starts.recv().await.unwrap();
        starts.recv().await.unwrap();
        starts.recv().await.unwrap();
        let run_id = run.id;
        let before = engine
            .access(move |store| store.read(run_id).map_err(|error| error.to_string()))
            .await
            .unwrap();
        assert_eq!(before.tasks[3].status, TaskStatus::Queued);
        engine
            .access(move |store| {
                store
                    .cancel(run_id, first)
                    .map_err(|error| error.to_string())
            })
            .await
            .unwrap();
        engine.cancel_changed();
        assert_eq!(starts.recv().await.unwrap(), run.tasks[3].id);
        let after = engine
            .access(move |store| store.read(run_id).map_err(|error| error.to_string()))
            .await
            .unwrap();
        let cancelled = after.tasks.iter().find(|task| task.id == first).unwrap();
        assert_eq!(cancelled.status, TaskStatus::Cancelled);
    })
    .await;
    scheduler.abort();
    let _ = scheduler.await;
    result.unwrap();
}
