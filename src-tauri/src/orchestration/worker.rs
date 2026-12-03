use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin};
use tokio::time::timeout;

use super::engine::{Cancellation, Executor, TaskFeed};
use super::model::{Check, CheckStatus, Claim, Outcome, Report};
use super::origin::workspace_path;
use crate::pi_runtime_command::Runtime;

const TIME_LIMIT: Duration = Duration::from_secs(15 * 60);
// An 8,000-character result can expand to 48,000 escaped JSON bytes.
const OUTPUT_LIMIT: usize = 128 * 1024;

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
    let mut request = serde_json::to_vec(&json!({
        "goal": claim.goal,
        "instruction": claim.input.instruction,
        "model": claim.model,
        "access": claim.input.access,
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
        result = timeout(TIME_LIMIT, exchange_with_feed(&mut child, &request, Some((feed, sent_cursor)))) => {
            match result {
                Ok(Ok(output)) => parse_outcome(&output),
                Ok(Err(error)) => {
                    stop(&mut child).await?;
                    Err(error)
                }
                Err(_) => {
                    stop(&mut child).await?;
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
    on_delta: impl FnMut(&str),
) -> Result<Vec<u8>, String> {
    let _stdin = begin_exchange(child, request).await?;
    collect(child, on_delta).await
}

async fn exchange_with_feed(
    child: &mut Child,
    request: &[u8],
    feed: Option<(TaskFeed, i64)>,
) -> Result<Vec<u8>, String> {
    let mut stdin = begin_exchange(child, request).await?;
    let result = collect(child, |_| {});
    tokio::pin!(result);
    let Some((feed, cursor)) = feed else {
        return result.await;
    };
    tokio::select! {
        output = &mut result => output,
        sent = forward_inputs(&mut stdin, feed, cursor) => {
            sent?;
            result.await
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

async fn forward_inputs(
    stdin: &mut ChildStdin,
    mut feed: TaskFeed,
    mut cursor: i64,
) -> Result<(), String> {
    loop {
        let inputs = feed.next(cursor).await?;
        cursor = inputs.last().map_or(cursor, |input| input.id);
        let mut frame = serde_json::to_vec(&inputs).map_err(|error| error.to_string())?;
        frame.push(b'\n');
        if let Err(error) = stdin.write_all(&frame).await {
            if error.kind() == std::io::ErrorKind::BrokenPipe {
                return Ok(());
            }
            return Err(error.to_string());
        }
    }
}

async fn collect(child: &mut Child, on_delta: impl FnMut(&str)) -> Result<Vec<u8>, String> {
    let stdout = child.stdout.take().ok_or("缺少任务输出管道")?;
    let mut stderr = child.stderr.take().ok_or("缺少任务诊断管道")?;
    let mut diagnostics = tokio::io::sink();
    let (output, _, status) = tokio::try_join!(
        read_frames(stdout, on_delta),
        tokio::io::copy(&mut stderr, &mut diagnostics),
        child.wait(),
    )
    .map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(format!("编排进程异常退出（{status}）"));
    }
    Ok(output)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReplyDelta {
    reply_delta: String,
}

async fn read_frames(
    stdout: impl AsyncRead + Unpin,
    mut on_delta: impl FnMut(&str),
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
            on_delta(&delta.reply_delta);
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
        let frames = b"{\"replyDelta\":\"first\"}\n{\"replyDelta\":\" second\"}\n{\"report\":{}}\n";
        let mut deltas = String::new();
        let result = read_frames(&frames[..], |delta| deltas.push_str(delta))
            .await
            .unwrap();
        assert_eq!(deltas, "first second");
        assert_eq!(result, b"{\"report\":{}}\n");
    }
}

fn parse_outcome(output: &[u8]) -> Result<Outcome, String> {
    match serde_json::from_slice(output).map_err(|_| "编排进程返回无效的任务结果")? {
        outcome @ (Outcome::Succeeded { .. }
        | Outcome::NeedsReview { .. }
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
