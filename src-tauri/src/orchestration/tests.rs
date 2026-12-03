use super::model::{Draft, ModelRef, Outcome, Report, TaskAccess, TaskInput, TaskStatus};
use super::origin::Origin;
use super::store::Store;

pub(super) fn draft(root: &std::path::Path, request_id: &str) -> Draft {
    Draft {
        request_id: request_id.into(),
        origin: Origin::Conversation {
            session_id: "conversation-a".into(),
        },
        workspace: root.to_string_lossy().into_owned(),
        goal: "Inspect the workspace".into(),
        model: ModelRef {
            provider: "demo".into(),
            id: "default".into(),
        },
        tasks: vec![TaskInput {
            title: "Inspect".into(),
            instruction: "Summarize project structure".into(),
            access: TaskAccess::ReadOnly,
        }],
    }
    .validated()
    .unwrap()
}

#[test]
fn drafts_are_idempotent_and_wait_for_approval() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::open(root.path()).unwrap();
    let input = draft(root.path(), "request-a");
    let run = store.create(input.clone()).unwrap();
    assert_eq!(store.create(input.clone()).unwrap().id, run.id);
    assert_eq!(store.list(input.origin.clone()).unwrap(), [run.id]);
    assert!(store
        .list(Origin::Conversation {
            session_id: "conversation-b".into()
        })
        .unwrap()
        .is_empty());
    let mut conflicting = input;
    conflicting.goal = "Changed".into();
    assert!(store.create(conflicting).is_err());
    assert!(store.claim().unwrap().is_none());
    assert!(!store.has_active_tasks().unwrap());

    store.approve(run.id).unwrap();
    assert!(store.has_active_tasks().unwrap());
    let claim = store.claim().unwrap().unwrap();
    assert_eq!(claim.run_id, run.id);
    store.approve(run.id).unwrap();
    assert!(store.claim().unwrap().is_none());
    store
        .finish(
            &claim,
            &Outcome::Succeeded {
                report: Report {
                    text: "Done".into(),
                    session_path: None,
                    ..Default::default()
                },
            },
        )
        .unwrap();
    let finished = store.read(run.id).unwrap();
    assert!(!store.has_active_tasks().unwrap());
    assert_eq!(finished.revision, run.revision + 3);
    assert_eq!(finished.tasks[0].status, TaskStatus::Succeeded);
    assert!(finished.tasks[0].started_at.is_some());
    assert!(finished.tasks[0].finished_at >= finished.tasks[0].started_at);
}

#[test]
fn reopening_keeps_queue_and_requires_explicit_retry_of_interrupted_work() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::open(root.path()).unwrap();
    assert!(Store::open(root.path()).is_err());
    let first = store.create(draft(root.path(), "a")).unwrap();
    let second = store.create(draft(root.path(), "b")).unwrap();
    store.approve(first.id).unwrap();
    store.approve(second.id).unwrap();
    let interrupted = store.claim().unwrap().unwrap();
    assert_eq!(interrupted.run_id, first.id);
    drop(store);
    let mut store = Store::open(root.path()).unwrap();
    let task = store.read(first.id).unwrap().tasks.remove(0);
    assert_eq!(task.status, TaskStatus::Interrupted);
    assert!(matches!(task.outcome, Some(Outcome::Interrupted)));
    assert_eq!(store.claim().unwrap().unwrap().run_id, second.id);
    assert!(store.claim().unwrap().is_none());

    store.retry(first.id, task.id, task.attempt).unwrap();
    let retried = store.claim().unwrap().unwrap();
    assert_eq!(retried.attempt, 2);
    store
        .finish(
            &interrupted,
            &Outcome::Failed {
                error: "stale attempt".into(),
            },
        )
        .unwrap();
    assert_eq!(
        store.read(first.id).unwrap().tasks[0].status,
        TaskStatus::Running
    );
    store
        .finish(
            &retried,
            &Outcome::Failed {
                error: "second failure".into(),
            },
        )
        .unwrap();
    store.retry(first.id, task.id, task.attempt).unwrap();
    assert!(store.claim().unwrap().is_none());
}

#[test]
fn a_cancel_request_wins_against_an_uncommitted_worker_result() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::open(root.path()).unwrap();
    let mut input = draft(root.path(), "a");
    input.tasks.push(input.tasks[0].clone());
    let run = store.create(input).unwrap();
    store.approve(run.id).unwrap();
    let claim = store.claim().unwrap().unwrap();
    assert!(!store.is_cancelling(&claim).unwrap());
    assert_eq!(
        store.cancel(run.id, claim.task_id).unwrap().tasks[0].status,
        TaskStatus::Cancelling
    );
    assert!(store.is_cancelling(&claim).unwrap());
    store.cancel(run.id, run.tasks[1].id).unwrap();
    assert!(store.claim().unwrap().is_none());
    store
        .finish(
            &claim,
            &Outcome::Failed {
                error: "exited".into(),
            },
        )
        .unwrap();
    let run = store.read(run.id).unwrap();
    assert!(matches!(run.tasks[0].outcome, Some(Outcome::Cancelled)));
    assert_eq!(run.tasks[1].status, TaskStatus::Cancelled);
    assert_eq!(run.tasks[1].attempt, 0);
}
