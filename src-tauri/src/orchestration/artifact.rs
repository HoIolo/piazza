use std::io::Read;
use std::path::PathBuf;
use std::process::Command;

use super::domain::PatchApplyResult;
use super::model::{Outcome, TaskStatus};
use super::{engine, notify, string_error, Host};

const MAX_PATCH: u64 = 2 * 1024 * 1024;

fn load_patch_file(
    workspace_root_data: &std::path::Path,
    task_id: i64,
    attempt: i64,
) -> Result<(PathBuf, String), String> {
    let root = dunce::canonicalize(workspace_root_data).map_err(|error| error.to_string())?;
    let path = dunce::canonicalize(
        root.join(task_id.to_string())
            .join(format!("{attempt}.patch")),
    )
    .map_err(|error| error.to_string())?;
    if !path.starts_with(&root) || !path.is_file() {
        return Err("无法读取该工单的补丁".into());
    }
    let mut text = String::new();
    std::fs::File::open(&path)
        .map_err(|error| error.to_string())?
        .take(MAX_PATCH + 1)
        .read_to_string(&mut text)
        .map_err(|error| error.to_string())?;
    if text.len() as u64 > MAX_PATCH {
        return Err("补丁大于 2 MiB".into());
    }
    Ok((path, text))
}

fn git_cmd(cwd: &str) -> Command {
    let mut cmd = Command::new("git");
    crate::win_console::hide_console_std(&mut cmd);
    cmd.current_dir(cwd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", "core.autocrlf=false"]);
    cmd
}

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
                        && matches!(
                            task.status,
                            TaskStatus::Succeeded | TaskStatus::AwaitingReview | TaskStatus::Failed
                        )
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
            let (_, text) = load_patch_file(&root, task_id, attempt)?;
            Ok(text)
        })
        .await
}

/// Applies the isolated ticket patch cleanly to the user's real workspace after `git apply --check --3way`.
pub(crate) async fn orchestration_apply_patch(
    app: Host,
    run_id: i64,
    task_id: i64,
    attempt: i64,
) -> Result<PatchApplyResult, String> {
    let engine = engine(&app).await?;
    let (workspace, files, patch_path) = engine
        .access(move |store| {
            let run = store.read(run_id).map_err(string_error)?;
            let task = run
                .tasks
                .iter()
                .find(|t| t.id == task_id && t.attempt == attempt)
                .ok_or("工单版本已变更，请刷新后重试")?;
            let changes = task
                .outcome
                .as_ref()
                .and_then(Outcome::report)
                .and_then(|r| r.changes.as_ref())
                .ok_or("此工单没有可应用的补丁")?;
            if changes.files.is_empty() {
                return Err("此工单没有文件改动".into());
            }
            let root = crate::data_dir::data_root()?
                .join("orchestration")
                .join("workspaces");
            let (patch_path, _) = load_patch_file(&root, task_id, attempt)?;
            Ok((run.workspace, changes.files.clone(), patch_path))
        })
        .await?;

    let ws_clone = workspace.clone();
    let patch_clone = patch_path.clone();
    tokio::task::spawn_blocking(move || {
        let patch_arg = patch_clone.to_string_lossy().into_owned();
        let check = git_cmd(&ws_clone)
            .args(["apply", "--check", "--3way", &patch_arg])
            .output()
            .map_err(|e| format!("无法执行 git apply 预检：{e}"))?;
        if !check.status.success() {
            let stderr = String::from_utf8_lossy(&check.stderr).trim().to_owned();
            return Err(format!(
                "补丁与当前工作区存在冲突，未改动任何文件（可改用「创建新分支」安全落地）：{stderr}"
            ));
        }
        let apply = git_cmd(&ws_clone)
            .args(["apply", "--3way", &patch_arg])
            .output()
            .map_err(|e| format!("应用补丁失败：{e}"))?;
        if !apply.status.success() {
            let stderr = String::from_utf8_lossy(&apply.stderr).trim().to_owned();
            return Err(format!("应用补丁失败：{stderr}"));
        }
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| e.to_string())??;

    engine
        .access(move |store| store.accept_review_task(run_id, task_id, Some("workspace")))
        .await?;
    notify(&app, run_id);

    Ok(PatchApplyResult {
        mode: "workspace".into(),
        target: workspace,
        summary: format!("已将 {} 个文件的补丁安全应用到当前工作区", files.len()),
        files,
    })
}

/// Lands the isolated ticket patch onto a dedicated git branch `piazza/ticket-<id>` without touching current working files.
pub(crate) async fn orchestration_create_branch(
    app: Host,
    run_id: i64,
    task_id: i64,
    attempt: i64,
) -> Result<PatchApplyResult, String> {
    let engine = engine(&app).await?;
    let (workspace, title, files, patch_path) = engine
        .access(move |store| {
            let run = store.read(run_id).map_err(string_error)?;
            let task = run
                .tasks
                .iter()
                .find(|t| t.id == task_id && t.attempt == attempt)
                .ok_or("工单版本已变更，请刷新后重试")?;
            let changes = task
                .outcome
                .as_ref()
                .and_then(Outcome::report)
                .and_then(|r| r.changes.as_ref())
                .ok_or("此工单没有可提交的补丁")?;
            if changes.files.is_empty() {
                return Err("此工单没有文件改动".into());
            }
            let root = crate::data_dir::data_root()?
                .join("orchestration")
                .join("workspaces");
            let (patch_path, _) = load_patch_file(&root, task_id, attempt)?;
            Ok((
                run.workspace,
                task.input.title.clone(),
                changes.files.clone(),
                patch_path,
            ))
        })
        .await?;

    let branch = format!("piazza/ticket-{task_id}-a{attempt}");
    let branch_clone = branch.clone();
    let ws_clone = workspace.clone();
    let title_clone = title.clone();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let wt_dir = patch_path
        .parent()
        .ok_or("无效的补丁目录")?
        .join(format!("branch-wt-{stamp:x}"));
    tokio::task::spawn_blocking(move || {
        let wt_path = wt_dir.to_string_lossy().into_owned();
        let add = git_cmd(&ws_clone)
            .args(["worktree", "add", "-B", &branch_clone, &wt_path, "HEAD"])
            .output()
            .map_err(|e| format!("创建隔离分支失败：{e}"))?;
        if !add.status.success() {
            let stderr = String::from_utf8_lossy(&add.stderr).trim().to_owned();
            return Err(format!("创建隔离分支失败：{stderr}"));
        }

        let outcome = (|| -> Result<(), String> {
            let patch_arg = patch_path.to_string_lossy().into_owned();
            let apply = git_cmd(&wt_path)
                .args(["apply", "--3way", &patch_arg])
                .output()
                .map_err(|e| format!("在新分支应用补丁失败：{e}"))?;
            if !apply.status.success() {
                let stderr = String::from_utf8_lossy(&apply.stderr).trim().to_owned();
                return Err(format!("在新分支应用补丁失败：{stderr}"));
            }
            let stage = git_cmd(&wt_path)
                .args(["add", "--all"])
                .output()
                .map_err(|e| format!("暂存改动失败：{e}"))?;
            if !stage.status.success() {
                return Err("暂存分支改动失败".into());
            }
            let msg = format!("super-agent(ticket #{task_id}): {title_clone}");
            let commit = git_cmd(&wt_path)
                .args([
                    "-c",
                    "user.name=Piazza Super Agent",
                    "-c",
                    "user.email=super-agent@piazza.local",
                    "commit",
                    "--no-gpg-sign",
                    "-m",
                    &msg,
                ])
                .output()
                .map_err(|e| format!("提交分支失败：{e}"))?;
            if !commit.status.success() {
                let stderr = String::from_utf8_lossy(&commit.stderr).trim().to_owned();
                return Err(format!("提交分支失败：{stderr}"));
            }
            Ok(())
        })();

        let _ = git_cmd(&ws_clone)
            .args(["worktree", "remove", "--force", &wt_path])
            .output();
        let _ = std::fs::remove_dir_all(&wt_dir);
        outcome
    })
    .await
    .map_err(|e| e.to_string())??;

    let applied_ref = format!("branch:{branch}");
    let ref_clone = applied_ref.clone();
    engine
        .access(move |store| store.accept_review_task(run_id, task_id, Some(&ref_clone)))
        .await?;
    notify(&app, run_id);

    Ok(PatchApplyResult {
        mode: "branch".into(),
        target: branch.clone(),
        summary: format!("已将 {} 个文件的改动提交至新分支 {branch}", files.len()),
        files,
    })
}
