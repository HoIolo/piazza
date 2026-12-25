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
            thinking_level: None,
        },
        tasks: vec![TaskInput {
            title: "Inspect".into(),
            instruction: "Summarize project structure".into(),
            access: TaskAccess::ReadOnly,
            agent_id: None,
            thinking_level: None,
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

#[test]
fn manual_policy_gates_edits_in_attention_and_ask_human_roundtrip_wakes_ticket() {
    use super::domain::{AttentionKind, AutonomyLevel, HumanQuestion, WorkspacePolicy};
    use super::model::Changes;

    let root = tempfile::tempdir().unwrap();
    let mut store = Store::open(root.path()).unwrap();
    let ws = super::origin::workspace_path(root.path().to_str().unwrap()).unwrap();
    store
        .set_policy(&WorkspacePolicy {
            workspace: ws.clone(),
            autonomy: AutonomyLevel::Manual,
            allow_shell_checks: true,
        })
        .unwrap();

    let mut plan = draft(root.path(), "super-agent-flow");
    plan.tasks.push(TaskInput {
        title: "Edit renderer".into(),
        instruction: "Adjust padding".into(),
        access: TaskAccess::WorkspaceCopy,
        agent_id: None,
        thinking_level: Some("high".into()),
    });
    let plan = plan.validated().unwrap();
    let msg = super::chat_store::Message {
        chat_id: "conversation-a".into(),
        request_id: "req-1".into(),
        workspace: ws.clone(),
        text: "Investigate and edit".into(),
        model: plan.model.clone(),
        target_task_id: None,
    }
    .validated()
    .unwrap();
    let turn_id = store.start_turn(&msg).unwrap().unwrap();
    let run_id = store
        .finish_turn(
            turn_id,
            &super::chat_store::Reply {
                reply: "Plan ready".into(),
                suggestions: vec![],
            },
            Some(&plan),
        )
        .unwrap()
        .unwrap();

    // Read-only task queued automatically, edit task waits in AwaitingApproval.
    let run = store.read(run_id).unwrap();
    assert_eq!(run.tasks[0].status, TaskStatus::Queued);
    assert_eq!(run.tasks[1].status, TaskStatus::AwaitingApproval);
    assert!(run.tasks[1].mandate.is_some());
    let attention = store.attention_items().unwrap();
    assert!(attention
        .iter()
        .any(|item| item.task_id == run.tasks[1].id && item.kind == AttentionKind::AwaitingApproval));

    // Claim read-only task and simulate ask_human suspending it.
    let claim = store.claim().unwrap().unwrap();
    assert_eq!(claim.task_id, run.tasks[0].id);
    store
        .finish(
            &claim,
            &Outcome::AwaitingAnswer {
                question: HumanQuestion {
                    question: "Keep light theme border?".into(),
                    options: vec!["Yes".into(), "No".into()],
                    context: "Ambiguous spec".into(),
                },
                report: None,
            },
        )
        .unwrap();
    let attention = store.attention_items().unwrap();
    assert_eq!(attention[0].kind, AttentionKind::AwaitingAnswer);
    assert_eq!(attention[0].task_id, claim.task_id);

    // Human answers -> ticket re-queues with answer in mailbox.
    store.answer_task(run_id, claim.task_id, "Yes, keep 1px").unwrap();
    let resumed = store.claim().unwrap().unwrap();
    assert_eq!(resumed.task_id, claim.task_id);
    let mail = store.inputs_after(claim.task_id, 0).unwrap();
    assert_eq!(mail.len(), 1);
    store
        .finish(
            &resumed,
            &Outcome::Succeeded {
                report: Report {
                    text: "Verified padding and border behavior in renderer".into(),
                    input_cursor: mail[0].id,
                    ..Default::default()
                },
            },
        )
        .unwrap();

    // Approve edit task -> finishes with AwaitingReview -> accept lands it as Succeeded.
    store.approve_task(run_id, run.tasks[1].id).unwrap();
    let edit_claim = store.claim().unwrap().unwrap();
    assert_eq!(edit_claim.task_id, run.tasks[1].id);
    store
        .finish(
            &edit_claim,
            &Outcome::AwaitingReview {
                report: Report {
                    text: "Updated padding cleanly".into(),
                    changes: Some(Changes {
                        files: vec!["src/app.rs".into()],
                        checks: vec![],
                    }),
                    ..Default::default()
                },
            },
        )
        .unwrap();
    let attention = store.attention_items().unwrap();
    assert!(attention
        .iter()
        .any(|i| i.task_id == edit_claim.task_id && i.kind == AttentionKind::AwaitingReview && i.can_apply_patch));
    let accepted = store
        .accept_review_task(run_id, edit_claim.task_id, Some("workspace"))
        .unwrap();
    assert_eq!(accepted.tasks[1].status, TaskStatus::Succeeded);
    assert_eq!(accepted.tasks[1].applied_ref.as_deref(), Some("workspace"));

    // Outbox has durable memoryDistill effect and deduplicates on reopen.
    let effect = store.claim_outbox().unwrap().unwrap();
    assert!(!effect.dedupe_key.is_empty());
    drop(store);
    let mut reopened = Store::open(root.path()).unwrap();
    let recovered = reopened.claim_outbox().unwrap().unwrap();
    assert_eq!(recovered.id, effect.id);
}

#[test]
fn migrates_legacy_v5_database_to_v6_with_intact_foreign_keys() {
    let root = tempfile::tempdir().unwrap();
    let db_path = root.path().join("tasks.sqlite3");
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    for sql in [
        include_str!("schema.sql"),
        include_str!("chat.sql"),
        include_str!("chat-delivery.sql"),
        include_str!("task-inputs.sql"),
        include_str!("local-test.sql"),
    ] {
        conn.execute_batch(sql).unwrap();
    }
    let input = draft(root.path(), "legacy-v5");
    conn.execute(
        "INSERT INTO runs (id, origin, request_id, workspace, goal, model) VALUES (1, ?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            serde_json::to_string(&input.origin).unwrap(),
            input.request_id,
            input.workspace,
            input.goal,
            serde_json::to_string(&input.model).unwrap(),
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO tasks (id, run_id, input, status) VALUES (10, 1, ?1, 'succeeded')",
        [serde_json::to_string(&input.tasks[0]).unwrap()],
    )
    .unwrap();
    drop(conn);

    let store = Store::open(root.path()).unwrap();
    let run = store.read(1).unwrap();
    assert_eq!(run.tasks.len(), 1);
    assert_eq!(run.tasks[0].id, 10);
    assert_eq!(run.tasks[0].status, TaskStatus::Succeeded);
    let fk_violations: i64 = store
        .db
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fk_violations, 0);
}
