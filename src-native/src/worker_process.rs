use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStderr, ChildStdin, ChildStdout},
    sync::{mpsc as async_mpsc, oneshot},
    time,
};

use crate::{
    config,
    pi_runtime_command::Runtime,
    protocol::{self, Event},
};

pub(super) enum Mode {
    Chat,
    Ephemeral,
    Accounts,
}

pub(super) async fn run(
    cwd: String,
    session: Option<String>,
    model: Option<(String, String)>,
    mode: Mode,
    mut commands: async_mpsc::Receiver<Value>,
    mut shutdown: oneshot::Receiver<()>,
    publish: &impl Fn(Event),
) -> Result<(), String> {
    let runtime = runtime_path()?;
    let mut command = Runtime::from_directory(runtime.clone())?.command("worker.mjs", &cwd)?;
    command.arg(match mode {
        Mode::Chat => "--auto-title",
        Mode::Ephemeral => "--no-session",
        Mode::Accounts => "--accounts",
    });
    if !matches!(mode, Mode::Accounts) {
        configure_chat(
            &runtime,
            &mut command,
            matches!(mode, Mode::Chat),
            session,
            model,
        );
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("启动 Pi 失败：{error}"))?;
    let (mut input, output, stderr) = take_pipes(&mut child)?;
    let stderr = tokio::spawn(stderr_tail(stderr));
    let reply = relay(&mut input, output, &mut commands, &mut shutdown, publish).await;
    if reply.is_err() {
        let detail = time::timeout(Duration::from_millis(250), stderr)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();
        return reply.map_err(|error| {
            if detail.is_empty() {
                error
            } else {
                format!("{error}\n{detail}")
            }
        });
    }
    stderr.abort();
    Ok(())
}

fn configure_chat(
    runtime: &Path,
    command: &mut tokio::process::Command,
    main_chat: bool,
    session: Option<String>,
    model: Option<(String, String)>,
) {
    if main_chat {
        if let Some(resources) = runtime.parent() {
            for name in ["task-plan.ts", "ask-user-question.ts"] {
                let extension = resources.join(name);
                if extension.is_file() {
                    command
                        .arg("--extension")
                        .arg(dunce::simplified(&extension));
                }
            }
        }
        crate::computer_use::apply_env(command);
    } else {
        command.env("PIAZZA_OCU_ENABLED", "0");
    }
    if let Some(level) = config::project_trust_level() {
        command.args(["--project-trust", &level]);
    }
    if let Some(path) = session {
        command.args(["--session", &path]);
    } else if let Some((provider, model_id)) = model {
        command.args(["--provider", &provider, "--model", &model_id]);
    }
}

fn take_pipes(child: &mut Child) -> Result<(ChildStdin, ChildStdout, ChildStderr), String> {
    match (child.stdin.take(), child.stdout.take(), child.stderr.take()) {
        (Some(input), Some(output), Some(stderr)) => Ok((input, output, stderr)),
        _ => Err("无法连接 Pi 的输入输出".into()),
    }
}

async fn relay(
    input: &mut ChildStdin,
    output: ChildStdout,
    commands: &mut async_mpsc::Receiver<Value>,
    shutdown: &mut oneshot::Receiver<()>,
    publish: &impl Fn(Event),
) -> Result<(), String> {
    let mut lines = BufReader::new(output).lines();
    loop {
        tokio::select! {
            _ = &mut *shutdown => return Ok(()),
            line = lines.next_line() => match line.map_err(|error| error.to_string())? {
                Some(line) => { if let Some(event) = protocol::parse(&line) { publish(event); } }
                None => return Err("Pi 进程已退出".into()),
            },
            command = commands.recv() => {
                let Some(command) = command else { return Ok(()) };
                let mut line = Vec::new();
                if let Some(proxy) = crate::pi_runtime_command::system_proxy::before_command(&command) {
                    serde_json::to_writer(&mut line, &proxy).map_err(|error| error.to_string())?;
                    line.push(b'\n');
                }
                serde_json::to_writer(&mut line, &command).map_err(|error| error.to_string())?;
                line.push(b'\n');
                tokio::select! {
                    _ = &mut *shutdown => return Ok(()),
                    result = time::timeout(Duration::from_secs(5), input.write_all(&line)) => {
                        result.map_err(|_| "写入 Pi 超时".to_owned())?.map_err(|error| error.to_string())?;
                    }
                }
            }
        }
    }
}

async fn stderr_tail(stderr: ChildStderr) -> String {
    let mut lines = BufReader::new(stderr).lines();
    let mut last = String::new();
    while let Ok(Some(line)) = lines.next_line().await {
        if !line.trim().is_empty() {
            last = line.chars().take(500).collect();
        }
    }
    last
}

pub fn runtime_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("PIAZZA_PI_RUNTIME_DIR") {
        return Ok(path.into());
    }
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let package = executable.parent().unwrap_or(Path::new("."));
    [
        package.join("resources/pi-runtime"),
        package.join("../Resources/pi-runtime"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/pi-runtime"),
    ]
    .into_iter()
    .find(|path| path.join("worker.mjs").is_file())
    .ok_or_else(|| "找不到内置 Pi 运行时，请从 Piazza 安装包或 npm run dev:app 启动".into())
}
