use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use cpui::Waker;
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use super::{ReleaseInfo, install};
use crate::{pi_runtime_command::Runtime, worker_process};

pub(super) enum WorkerEvent {
    CheckDone {
        silent: bool,
        result: Result<Option<ReleaseInfo>, String>,
    },
    DownloadProgress {
        downloaded: u64,
        total: u64,
        bytes_per_sec: u64,
    },
    DownloadExtracting,
    DownloadReady {
        staged_path: PathBuf,
    },
    DownloadError {
        message: String,
    },
    DownloadCancelled,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ScriptLine {
    Result {
        #[serde(rename = "hasUpdate")]
        has_update: bool,
        version: Option<String>,
        tag: Option<String>,
        title: Option<String>,
        notes: Option<String>,
        #[serde(rename = "publishedAt")]
        published_at: Option<String>,
        #[serde(rename = "htmlUrl")]
        html_url: Option<String>,
        #[serde(rename = "assetName")]
        asset_name: Option<String>,
        #[serde(rename = "assetUrl")]
        asset_url: Option<String>,
        #[serde(rename = "assetSize")]
        asset_size: Option<u64>,
    },
    Progress {
        downloaded: u64,
        total: u64,
        #[serde(rename = "bytesPerSec")]
        bytes_per_sec: u64,
    },
    Done {
        path: String,
    },
    Error {
        message: String,
    },
}

pub(super) fn spawn_check(
    waker: Waker,
    proxy_address: String,
    silent: bool,
) -> mpsc::Receiver<WorkerEvent> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = run_check(&proxy_address);
        let _ = tx.send(WorkerEvent::CheckDone { silent, result });
        waker.wake();
    });
    rx
}

fn run_check(proxy_address: &str) -> Result<Option<ReleaseInfo>, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "无法初始化更新检查线程".to_owned())?;
    rt.block_on(async {
        let directory = worker_process::runtime_path()?;
        let runtime = Runtime::from_directory(directory)?;
        let mut command = runtime.command("updater.mjs", "")?;
        command
            .env_remove("OPENAI_API_KEY")
            .env_remove("OPENAI_ADMIN_KEY");
        let payload = serde_json::json!({
            "action": "check",
            "currentVersion": env!("CARGO_PKG_VERSION"),
            "proxyAddress": proxy_address,
        })
        .to_string();
        let mut child = command.spawn().map_err(|_| "无法启动更新检查进程".to_owned())?;
        let mut stdin = child.stdin.take().ok_or("无法打开更新检查通道")?;
        let output = tokio::time::timeout(Duration::from_secs(20), async move {
            stdin.write_all(payload.as_bytes()).await?;
            drop(stdin);
            child.wait_with_output().await
        })
        .await
        .map_err(|_| "检查更新超时，请稍后重试".to_owned())?
        .map_err(|_| "无法读取更新检查结果".to_owned())?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines().rev() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(parsed) = serde_json::from_str::<ScriptLine>(trimmed) {
                match parsed {
                    ScriptLine::Result {
                        has_update,
                        version,
                        tag,
                        title,
                        notes,
                        published_at,
                        html_url,
                        asset_name,
                        asset_url,
                        asset_size,
                    } => {
                        if !has_update {
                            return Ok(None);
                        }
                        let version = version.unwrap_or_default();
                        let tag = tag.unwrap_or_else(|| format!("v{version}"));
                        return Ok(Some(ReleaseInfo {
                            title: title.unwrap_or_else(|| format!("Piazza {tag}")),
                            version,
                            tag,
                            notes: notes.unwrap_or_default(),
                            published_at: published_at.unwrap_or_default(),
                            html_url: html_url
                                .unwrap_or_else(|| "https://github.com/HoIolo/piazza/releases".into()),
                            asset_name,
                            asset_url,
                            asset_size: asset_size.unwrap_or(0),
                        }));
                    }
                    ScriptLine::Error { message } => return Err(message),
                    _ => {}
                }
            }
        }
        Err("无法解析更新服务返回，请检查网络连接".to_owned())
    })
}

pub(super) fn spawn_download(
    waker: Waker,
    info: ReleaseInfo,
    proxy_address: String,
    cancel: Arc<AtomicBool>,
) -> mpsc::Receiver<WorkerEvent> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let url = match info.asset_url.clone() {
            Some(url) => url,
            None => {
                let _ = tx.send(WorkerEvent::DownloadError {
                    message: "当前平台未找到可直接下载的安装包，请前往 GitHub 手动下载。".into(),
                });
                waker.wake();
                return;
            }
        };
        let file_name = info
            .asset_name
            .clone()
            .unwrap_or_else(|| format!("Piazza_{}.bin", info.version));
        let dest_dir = install::staging_dir(&info.version);
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(_) => {
                let _ = tx.send(WorkerEvent::DownloadError {
                    message: "无法初始化下载运行时".into(),
                });
                waker.wake();
                return;
            }
        };
        let downloaded_path = rt.block_on(async {
            let directory = worker_process::runtime_path()?;
            let runtime = Runtime::from_directory(directory)?;
            let mut command = runtime.command("updater.mjs", "")?;
            command
                .env_remove("OPENAI_API_KEY")
                .env_remove("OPENAI_ADMIN_KEY");
            let payload = serde_json::json!({
                "action": "download",
                "url": url,
                "destDir": dest_dir.to_string_lossy(),
                "fileName": file_name,
                "proxyAddress": proxy_address,
            })
            .to_string();
            let mut child = command.spawn().map_err(|_| "无法启动下载进程".to_owned())?;
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(payload.as_bytes()).await;
                drop(stdin);
            }
            let stdout = child.stdout.take().ok_or("无法读取下载进度")?;
            let mut lines = BufReader::new(stdout).lines();
            let mut done_path: Option<PathBuf> = None;
            let mut err_msg: Option<String> = None;

            loop {
                if cancel.load(Ordering::Relaxed) {
                    let _ = child.kill().await;
                    return Err("__CANCELLED__".to_owned());
                }
                match tokio::time::timeout(Duration::from_millis(200), lines.next_line()).await {
                    Ok(Ok(Some(line))) => {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        if let Ok(parsed) = serde_json::from_str::<ScriptLine>(trimmed) {
                            match parsed {
                                ScriptLine::Progress {
                                    downloaded,
                                    total,
                                    bytes_per_sec,
                                } => {
                                    let _ = tx.send(WorkerEvent::DownloadProgress {
                                        downloaded,
                                        total,
                                        bytes_per_sec,
                                    });
                                    waker.wake();
                                }
                                ScriptLine::Done { path } => {
                                    done_path = Some(PathBuf::from(path));
                                }
                                ScriptLine::Error { message } => {
                                    err_msg = Some(message);
                                }
                                _ => {}
                            }
                        }
                    }
                    Ok(Ok(None)) => break,
                    Ok(Err(_)) => break,
                    Err(_) => continue,
                }
            }
            let _ = child.wait().await;
            if cancel.load(Ordering::Relaxed) {
                return Err("__CANCELLED__".to_owned());
            }
            if let Some(msg) = err_msg {
                return Err(msg);
            }
            done_path.ok_or_else(|| "下载意外中断，请重试".to_owned())
        });

        match downloaded_path {
            Ok(path) => {
                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.send(WorkerEvent::DownloadCancelled);
                    waker.wake();
                    return;
                }
                let _ = tx.send(WorkerEvent::DownloadExtracting);
                waker.wake();
                match install::prepare_staged(&path, &info.version) {
                    Ok(staged_path) => {
                        let _ = tx.send(WorkerEvent::DownloadReady { staged_path });
                    }
                    Err(message) => {
                        let _ = tx.send(WorkerEvent::DownloadError { message });
                    }
                }
                waker.wake();
            }
            Err(msg) if msg == "__CANCELLED__" => {
                let _ = tx.send(WorkerEvent::DownloadCancelled);
                waker.wake();
            }
            Err(message) => {
                let _ = tx.send(WorkerEvent::DownloadError { message });
                waker.wake();
            }
        }
    });
    rx
}
