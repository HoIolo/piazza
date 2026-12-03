use std::io::Read;

use super::Host;

use super::model::{Outcome, TaskStatus};
use super::{engine, string_error};

const MAX_PATCH: u64 = 2 * 1024 * 1024;

pub(crate) async fn orchestration_patch(
    app: Host,
    run_id: i64,
    task_id: i64,
    attempt: i64,
) -> Result<String, String> {
    let engine = engine(&app).await?;
    engine
        .access(move |store| {
            let run = store.read(run_id).map_err(string_error)?;
            let changes = run
                .tasks
                .iter()
                .find(|task| {
                    task.id == task_id
                        && task.attempt == attempt
                        && matches!(task.status, TaskStatus::Succeeded | TaskStatus::Failed)
                })
                .and_then(|task| task.outcome.as_ref())
                .and_then(Outcome::report)
                .and_then(|report| report.changes.as_ref())
                .ok_or("此运行版本没有可审阅的补丁")?;
            if changes.files.is_empty() {
                return Err("此任务未产生文件改动".into());
            }
            let root = crate::data_dir::data_root()?
                .join("orchestration")
                .join("workspaces");
            let root = dunce::canonicalize(&root).map_err(|error| error.to_string())?;
            let path = dunce::canonicalize(
                root.join(task_id.to_string())
                    .join(format!("{attempt}.patch")),
            )
            .map_err(|error| error.to_string())?;
            if !path.starts_with(&root) || !path.is_file() {
                return Err("无法读取该工单的补丁".into());
            }
            let mut text = String::new();
            std::fs::File::open(path)
                .map_err(|error| error.to_string())?
                .take(MAX_PATCH + 1)
                .read_to_string(&mut text)
                .map_err(|error| error.to_string())?;
            if text.len() as u64 > MAX_PATCH {
                return Err("补丁大于 2 MiB".into());
            }
            Ok(text)
        })
        .await
}
