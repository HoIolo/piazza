use rusqlite::params;
use super::Host;

use super::model::{
    Check, CheckStatus, Outcome, Report, RunSnapshot, TaskAccess, TaskStatus, TestExecution,
    PROJECT_TEST,
};
use super::queue::QUEUE_ORDER;
use super::store::Store;
use super::{engine, notify, string_error};

pub(crate) async fn orchestration_approve_local_test(
    app: Host,
    run_id: i64,
    task_id: i64,
    attempt: i64,
) -> Result<RunSnapshot, String> {
    let engine = engine(&app).await?;
    let run = engine
        .access(move |store| store.approve_local_test(run_id, task_id, attempt))
        .await?;
    engine.wake();
    notify(&app, run_id);
    Ok(run)
}

impl Store {
    pub(super) fn approve_local_test(
        &self,
        run_id: i64,
        task_id: i64,
        attempt: i64,
    ) -> Result<RunSnapshot, String> {
        let run = self.read(run_id).map_err(string_error)?;
        let task = run
            .tasks
            .iter()
            .find(|task| task.id == task_id && task.attempt == attempt)
            .ok_or("工单版本已变更，请刷新后确认")?;
        let check = task
            .outcome
            .as_ref()
            .and_then(Outcome::report)
            .and_then(|report| report.changes.as_ref())
            .and_then(|changes| {
                changes
                    .checks
                    .iter()
                    .find(|check| check.label == PROJECT_TEST)
            });
        if task.status != TaskStatus::Failed
            || task.input.access != TaskAccess::WorkspaceCopy
            || !check.is_some_and(|check| check.status != CheckStatus::Passed)
        {
            return Err("当前工单没有待核验的 npm test".into());
        }
        self.db
            .execute(
                &format!(
                    "UPDATE tasks SET local_test = 1, status = 'queued', queued_at = {QUEUE_ORDER}
             WHERE id = ?1 AND run_id = ?2 AND attempt = ?3 AND status = 'failed'"
                ),
                params![task_id, run_id, attempt],
            )
            .map_err(string_error)?;
        self.read(run_id).map_err(string_error)
    }
}

pub(super) fn with_local_result(mut report: Report, mut result: Check) -> Outcome {
    result.label = PROJECT_TEST.into();
    result.execution = Some(TestExecution::Local);
    if let Some(changes) = &mut report.changes {
        if let Some(current) = changes
            .checks
            .iter_mut()
            .find(|check| check.label == PROJECT_TEST)
        {
            *current = result;
        }
        if changes.checks.iter().all(|check| {
            matches!(
                (&check.status, check.label.as_str()),
                (CheckStatus::Passed, _) | (CheckStatus::Unavailable, "项目测试")
            )
        }) {
            return Outcome::Succeeded { report };
        }
    }
    Outcome::NeedsReview { report }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchestration::{model::Changes, tests::draft};

    fn fixture(store: &mut Store, root: &std::path::Path) -> (i64, i64, i64) {
        let mut plan = draft(root, "local-test-approval");
        plan.tasks[0].access = TaskAccess::WorkspaceCopy;
        let run = store.create(plan).unwrap();
        store.approve(run.id).unwrap();
        let claim = store.claim().unwrap().unwrap();
        store
            .finish(
                &claim,
                &Outcome::NeedsReview {
                    report: Report {
                        changes: Some(Changes {
                            files: vec!["app.mjs".into()],
                            checks: vec![Check {
                                label: PROJECT_TEST.into(),
                                status: CheckStatus::Unavailable,
                                detail: "Fixture needs explicit local approval".into(),
                                execution: None,
                            }],
                        }),
                        ..Default::default()
                    },
                },
            )
            .unwrap();
        (run.id, claim.task_id, claim.attempt)
    }

    #[test]
    fn approved_test_reuses_the_artifact_and_updates_the_same_attempt() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        let (run, task, attempt) = fixture(&mut store, dir.path());
        assert!(store.approve_local_test(run, task, attempt - 1).is_err());
        store.approve_local_test(run, task, attempt).unwrap();
        assert!(store.approve_local_test(run, task, attempt).is_err());
        let claim = store.claim().unwrap().unwrap();
        assert_eq!(claim.attempt, attempt);
        let result = with_local_result(
            claim.local_test.clone().unwrap(),
            Check {
                label: String::new(),
                status: CheckStatus::Passed,
                detail: "Local fixture passed".into(),
                execution: None,
            },
        );
        store.finish(&claim, &result).unwrap();
        let run = store.read(run).unwrap();
        let task = &run.tasks[0];
        assert_eq!(task.status, TaskStatus::Succeeded);
        let checks = &task
            .outcome
            .as_ref()
            .unwrap()
            .report()
            .unwrap()
            .changes
            .as_ref()
            .unwrap()
            .checks;
        assert_eq!(checks[0].execution, Some(TestExecution::Local));
    }

    #[test]
    fn an_approved_but_unfinished_test_requires_confirmation_after_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        let (run, task, attempt) = fixture(&mut store, dir.path());
        store.approve_local_test(run, task, attempt).unwrap();
        let running = store.claim().unwrap().unwrap();
        assert!(running.local_test.is_some());
        drop(store);
        let mut reopened = Store::open(dir.path()).unwrap();
        assert!(reopened.claim().unwrap().is_none());
        assert_eq!(
            reopened.read(run).unwrap().tasks[0].status,
            TaskStatus::Failed
        );
        reopened.approve_local_test(run, task, attempt).unwrap();
        assert!(reopened.claim().unwrap().unwrap().local_test.is_some());
    }
}
