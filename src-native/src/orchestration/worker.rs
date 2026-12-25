use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin};
use tokio::time::timeout;

use super::diagnostics;
use super::domain::TaskProgress;
use super::engine::{Cancellation, Executor, TaskFeed};
use super::model::{Check, CheckStatus, Claim, Outcome, Report};
use super::origin::workspace_path;
use crate::pi_runtime_command::Runtime;

const TIME_LIMIT: Duration = Duration::from_secs(15 * 60);
// A 24,000-character result can expand cleanly inside the IPC frame buffer.
const OUTPUT_LIMIT: usize = 256 * 1024;

pub(super) struct PiExecutor(pub(super) Runtime);

impl Executor for PiExecutor {
    async fn run(&self, claim: Arc<Claim>, cancellation: Cancellation, feed: TaskFeed) -> Outcome {
        match run_worker(&self.0, &claim, cancellation, feed).await {
            Ok(outcome) => outcome,
            Err(error) => Outcome::Failed { error },
        }
    }
}

async fn run_worker(
    runtime: &Runtime,
    claim: &Claim,
    cancellation: Cancellation,
    feed: TaskFeed,
) -> Result<Outcome, String> {
    if let Some(previous) = &claim.local_test {
        return Ok(run_approved_test(runtime, claim, previous, cancellation).await);
    }
    check_workspace(claim)?;
    let inputs = feed.current(claim.input_cursor).await?;
    let sent_cursor = inputs.last().map_or(claim.input_cursor, |input| input.id);
    let time_limit = claim
        .mandate
        .as_ref()
        .map(|m| Duration::from_secs(m.max_duration_secs.clamp(120, 3600)))
        .unwrap_or(TIME_LIMIT);
    let profile = claim
        .input
        .agent_id
        .as_deref()
        .and_then(|aid| super::profiles::resolve_profile(Some(&claim.workspace), aid));
    let worker_model = profile
        .as_ref()
        .and_then(|p| p.model.clone())
        .unwrap_or_else(|| claim.model.clone());
    let worker_thinking_level = profile
        .as_ref()
        .and_then(|p| p.thinking_level.clone())
        .or_else(|| claim.input.thinking_level.clone())
        .or_else(|| claim.model.thinking_level.clone());
    let agent_profile_payload = profile.as_ref().map(|p| {
        json!({
            "id": p.id,
            "name": p.name,
            "systemPrompt": p.system_prompt,
        })
    });
    let mut request = serde_json::to_vec(&json!({
        "goal": claim.goal,
        "instruction": claim.input.instruction,
        "model": worker_model,
        "fallbackModel": claim.model,
        "thinkingLevel": worker_thinking_level,
        "access": claim.input.access,
        "mandate": claim.mandate,
        "agentProfile": agent_profile_payload,
        "taskId": claim.task_id,
        "attempt": claim.attempt,
        "inputCursor": claim.input_cursor,
        "inputs": inputs,
    }))
    .map_err(|error| error.to_string())?;
    request.push(b'\n');
    let mut child = runtime
        .command("orchestration-worker.mjs", &claim.workspace)?
        .spawn()
        .map_err(|error| format!("启动编排任务失败：{error}"))?;
    tokio::select! {
        result = cancellation => {
            stop(&mut child).await?;
            result?;
            Ok(Outcome::Cancelled)
        }
        result = timeout(time_limit, exchange_with_feed(&mut child, &request, Some((feed, sent_cursor)))) => {
            match result {
                Ok(Ok(output)) => {
                    let parsed = parse_outcome(&output);
                    if let Ok(Outcome::Failed { ref error }) = parsed {
                        diagnostics::record(
                            "worker",
                            &format!("task={} attempt={} model={}/{}", claim.task_id, claim.attempt, worker_model.provider, worker_model.id),
                            error,
                        );
                    }
                    parsed
                }
                Ok(Err(error)) => {
                    stop(&mut child).await?;
                    diagnostics::record(
                        "worker",
                        &format!("task={} attempt={} exchange-error", claim.task_id, claim.attempt),
                        &error,
                    );
                    Err(error)
                }
                Err(_) => {
                    stop(&mut child).await?;
                    diagnostics::record(
                        "worker",
                        &format!("task={} attempt={} timeout", claim.task_id, claim.attempt),
                        &format!("exceeded {}s limit", time_limit.as_secs()),
                    );
                    Err("编排任务超时".into())
                }
            }
        }
    }
}

fn check_workspace(claim: &Claim) -> Result<(), String> {
    if workspace_path(&claim.workspace)? == claim.workspace {
        Ok(())
    } else {
        Err("编排任务的工作目录已变更，请在新目录重新建计划".into())
    }
}

async fn run_approved_test(
    runtime: &Runtime,
    claim: &Claim,
    previous: &Report,
    cancellation: Cancellation,
) -> Outcome {
    #[derive(serde::Deserialize)]
    struct ResultFrame {
        check: Check,
    }

    let result = async {
        check_workspace(claim)?;
        let mut request = serde_json::to_vec(&json!({
            "kind": "localTest",
            "taskId": claim.task_id,
            "attempt": claim.attempt,
            "hasPatch": previous.changes.as_ref().is_some_and(|changes| !changes.files.is_empty()),
        }))
        .map_err(|error| error.to_string())?;
        request.push(b'\n');
        let mut child = runtime
            .command("orchestration-worker.mjs", &claim.workspace)?
            .spawn()
            .map_err(|error| format!("启动本机测试失败：{error}"))?;
        tokio::select! {
            result = cancellation => {
                // Dropping the exchange closes stdin, which lets the worker stop npm's process tree.
                if timeout(Duration::from_secs(5), child.wait()).await.is_err() {
                    stop(&mut child).await?;
                }
                result?;
                Ok(None)
            }
            result = timeout(TIME_LIMIT, exchange(&mut child, &request)) => {
                let output = match result {
                    Ok(result) => result?,
                    Err(_) => {
                        if timeout(Duration::from_secs(5), child.wait()).await.is_err() {
                            stop(&mut child).await?;
                        }
                        return Err("本机测试超时".into());
                    }
                };
                let result: ResultFrame = serde_json::from_slice(&output)
                    .map_err(|_| "本机测试返回了无效结果".to_string())?;
                Ok(Some(result.check))
            }
        }
    }
    .await;
    match result {
        Ok(Some(check)) => super::local_test::with_local_result(previous.clone(), check),
        Ok(None) => Outcome::Cancelled,
        Err(error) => super::local_test::with_local_result(
            previous.clone(),
            Check {
                label: String::new(),
                status: CheckStatus::Unavailable,
                detail: error,
                execution: None,
            },
        ),
    }
}

pub(super) async fn exchange(child: &mut Child, request: &[u8]) -> Result<Vec<u8>, String> {
    exchange_with_feed(child, request, None).await
}

pub(super) async fn exchange_reply(
    child: &mut Child,
    request: &[u8],
    on_reply: impl FnMut(Option<&str>),
) -> Result<Vec<u8>, String> {
    let _stdin = begin_exchange(child, request).await?;
    collect(child, on_reply, |_| {}).await
}

async fn exchange_with_feed(
    child: &mut Child,
    request: &[u8],
    feed: Option<(TaskFeed, i64)>,
) -> Result<Vec<u8>, String> {
    let mut stdin = begin_exchange(child, request).await?;
    let Some((feed, cursor)) = feed else {
        return collect(child, |_| {}, |_| {}).await;
    };
    let (progress_tx, mut progress_rx) = tokio::sync::mpsc::unbounded_channel::<TaskProgress>();
    let result = collect(child, |_| {}, move |progress| {
        let _ = progress_tx.send(progress);
    });
    tokio::pin!(result);
    let mut feed_for_inputs = feed;
    let mut cursor = cursor;
    loop {
        tokio::select! {
            output = &mut result => {
                while let Ok(progress) = progress_rx.try_recv() {
                    feed_for_inputs.report_progress(progress).await;
                }
                return output;
            }
            Some(progress) = progress_rx.recv() => {
                feed_for_inputs.report_progress(progress).await;
            }
            inputs = feed_for_inputs.next(cursor) => {
                let inputs = inputs?;
                cursor = inputs.last().map_or(cursor, |input| input.id);
                let mut frame = serde_json::to_vec(&inputs).map_err(|error| error.to_string())?;
                frame.push(b'\n');
                if let Err(error) = stdin.write_all(&frame).await {
                    if error.kind() != std::io::ErrorKind::BrokenPipe {
                        return Err(error.to_string());
                    }
                }
            }
        }
    }
}

async fn begin_exchange(child: &mut Child, request: &[u8]) -> Result<ChildStdin, String> {
    let mut stdin = child.stdin.take().ok_or("缺少任务输入管道")?;
    stdin
        .write_all(request)
        .await
        .map_err(|error| error.to_string())?;
    Ok(stdin)
}

async fn collect(
    child: &mut Child,
    on_reply: impl FnMut(Option<&str>),
    on_progress: impl FnMut(TaskProgress),
) -> Result<Vec<u8>, String> {
    let stdout = child.stdout.take().ok_or("缺少任务输出管道")?;
    let stderr = child.stderr.take().ok_or("缺少任务诊断管道")?;
    let (output, stderr_text, status) = tokio::try_join!(
        read_frames(stdout, on_reply, on_progress),
        read_bounded_stderr(stderr),
        child.wait(),
    )
    .map_err(|error| error.to_string())?;
    if !stderr_text.trim().is_empty() && (!status.success() || stderr_text.contains("[piazza-diag]")) {
        diagnostics::record(
            "pi-runtime",
            &format!("exit={status}"),
            &stderr_text,
        );
    }
    if !status.success() {
        let hint = stderr_text
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .map(|line| {
                let clipped: String = line.trim().chars().take(180).collect();
                format!("：{clipped}")
            })
            .unwrap_or_default();
        return Err(format!("编排进程异常退出（{status}）{hint}"));
    }
    Ok(output)
}

async fn read_bounded_stderr(mut stderr: impl AsyncRead + Unpin) -> std::io::Result<String> {
    const STDERR_CAP: usize = 16 * 1024;
    let mut captured = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = stderr.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        if captured.len() < STDERR_CAP {
            let take = (STDERR_CAP - captured.len()).min(n);
            captured.extend_from_slice(&buf[..take]);
        }
    }
    Ok(String::from_utf8_lossy(&captured).into_owned())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReplyDelta {
    reply_delta: String,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReplyReset {
    reply_reset: bool,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProgressFrame {
    progress: TaskProgress,
}

async fn read_frames(
    stdout: impl AsyncRead + Unpin,
    mut on_reply: impl FnMut(Option<&str>),
    mut on_progress: impl FnMut(TaskProgress),
) -> std::io::Result<Vec<u8>> {
    let mut input = BufReader::new(stdout.take((OUTPUT_LIMIT + 1) as u64));
    let mut bytes = 0;
    let mut line = Vec::new();
    let mut result = Vec::new();
    loop {
        let size = input.read_until(b'\n', &mut line).await?;
        if size == 0 {
            return Ok(result);
        }
        bytes += size;
        if bytes > OUTPUT_LIMIT {
            return Err(std::io::Error::other("编排任务输出超限"));
        }
        if !result.is_empty() {
            return Err(std::io::Error::other("编排结果之后还有额外输出"));
        }
        if let Ok(delta) = serde_json::from_slice::<ReplyDelta>(&line) {
            on_reply(Some(&delta.reply_delta));
            line.clear();
        } else if let Ok(reset) = serde_json::from_slice::<ReplyReset>(&line) {
            if reset.reply_reset {
                on_reply(None);
            }
            line.clear();
        } else if let Ok(frame) = serde_json::from_slice::<ProgressFrame>(&line) {
            on_progress(frame.progress);
            line.clear();
        } else {
            result = std::mem::take(&mut line);
        }
    }
}

#[cfg(test)]
mod frame_tests {
    use super::read_frames;

    #[tokio::test]
    async fn reply_deltas_are_published_without_changing_the_result() {
        let frames = b"{\"replyDelta\":\"first\"}\n{\"replyReset\":true}\n{\"replyDelta\":\"second\"}\n{\"report\":{}}\n";
        let mut deltas = String::new();
        let mut resets = 0usize;
        let result = read_frames(
            &frames[..],
            |evt| match evt {
                Some(delta) => deltas.push_str(delta),
                None => {
                    deltas.clear();
                    resets += 1;
                }
            },
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(resets, 1);
        assert_eq!(deltas, "second");
        assert_eq!(result, b"{\"report\":{}}\n");
    }

    #[tokio::test]
    async fn progress_frames_are_published_without_changing_the_result() {
        let frames = b"{\"progress\":{\"phase\":\"tool\",\"tool\":\"read\",\"summary\":\"read src/app.rs\",\"step\":2,\"updatedAt\":100}}\n{\"kind\":\"succeeded\",\"report\":{\"text\":\"ok\"}}\n";
        let mut steps = Vec::new();
        let result = read_frames(&frames[..], |_| {}, |p| steps.push(p.step))
            .await
            .unwrap();
        assert_eq!(steps, vec![2]);
        assert!(result.starts_with(b"{\"kind\":\"succeeded\""));
    }
}

fn parse_outcome(output: &[u8]) -> Result<Outcome, String> {
    match serde_json::from_slice(output).map_err(|_| "编排进程返回无效的任务结果")? {
        outcome @ (Outcome::Succeeded { .. }
        | Outcome::AwaitingReview { .. }
        | Outcome::NeedsReview { .. }
        | Outcome::AwaitingAnswer { .. }
        | Outcome::WatchdogPaused { .. }
        | Outcome::Failed { .. }) => Ok(outcome),
        _ => Err("编排进程返回了无效的任务状态".into()),
    }
}

async fn stop(child: &mut Child) -> Result<(), String> {
    child
        .kill()
        .await
        .map_err(|error| format!("无法停止编排进程：{error}"))
}
