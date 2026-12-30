use std::{path::PathBuf, process::Stdio};

use tokio::process::Command;

#[path = "pi_system_proxy.rs"]
pub(crate) mod system_proxy;

#[derive(Clone)]
pub(crate) struct Runtime {
    directory: PathBuf,
    agent_dir: PathBuf,
}

impl Runtime {
    pub(crate) fn from_directory(directory: PathBuf) -> Result<Self, String> {
        Ok(Self {
            directory,
            agent_dir: crate::data_dir::agent_dir()?,
        })
    }

    pub(crate) fn command(&self, entry: &str, cwd: &str) -> Result<Command, String> {
        // Node 的入口和模块解析无法处理 Windows 的扩展盘符路径。
        let runtime = dunce::simplified(&self.directory);
        let bin = runtime.join("bin");
        let node = bin.join(if cfg!(windows) { "node.exe" } else { "node" });
        let script = runtime.join(entry);
        if !node.is_file() || !script.is_file() {
            return Err(format!("Piazza 安装包缺少内置 Pi 运行时入口：{entry}"));
        }
        let inherited_path = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            std::iter::once(bin).chain(std::env::split_paths(&inherited_path)),
        )
        .map_err(|error| format!("无法设置内置运行时路径：{error}"))?;
        let mut command = Command::new(node);
        crate::win_console::hide_console_tokio(&mut command);
        if matches!(
            entry,
            "worker.mjs" | "orchestration-worker.mjs" | "proxy-check.mjs" | "updater.mjs"
        ) {
            system_proxy::attach(&mut command);
        }
        command
            .args([
                "--optimize-for-size",
                "--max-semi-space-size=2",
                "--expose-gc",
            ])
            .arg(script)
            .env("PATH", path)
            .env("PI_CODING_AGENT_DIR", &self.agent_dir)
            .env_remove("NODE_PATH")
            .env_remove("NODE_OPTIONS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(dir) = spawn_cwd(cwd)? {
            command.current_dir(dir);
        }
        Ok(command)
    }
}

pub(crate) fn spawn_cwd(cwd: &str) -> Result<Option<&str>, String> {
    if cwd.is_empty() {
        return Ok(None);
    }
    if !std::path::Path::new(cwd).is_dir() {
        return Err(format!("项目目录不存在：{cwd}"));
    }
    Ok(Some(cwd))
}
