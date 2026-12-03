use serde_json::Value;
use tokio::sync::mpsc;

#[cfg(target_os = "macos")]
struct DarwinHelper {
    child: tokio::process::Child,
    stdin: tokio::process::ChildStdin,
}

#[derive(Default)]
pub struct HelperBridge {
    #[cfg(target_os = "windows")]
    win: Option<crate::computer_use_win::WinOverlayClient>,
    #[cfg(target_os = "macos")]
    darwin: Option<DarwinHelper>,
}

impl HelperBridge {
    pub async fn send(&mut self, cmd: Value, events: &mpsc::UnboundedSender<Value>) {
        #[cfg(target_os = "windows")]
        {
            if self.win.is_none() {
                let tx = events.clone();
                self.win = crate::computer_use_win::WinOverlayClient::start(move |msg| {
                    let _ = tx.send(msg);
                })
                .ok();
            }
            if let Some(client) = self.win.as_ref()
                && client.send(cmd).is_err()
            {
                self.win = None;
            }
        }
        #[cfg(target_os = "macos")]
        {
            use std::process::Stdio;
            use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
            if self.darwin.is_none()
                && let Some(dir) = super::model::runtime_dir()
            {
                let bin = dir.join("ocu-overlay-helper");
                if bin.is_file()
                    && let Ok(mut child) = tokio::process::Command::new(bin)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null())
                        .kill_on_drop(true)
                        .spawn()
                    && let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take())
                {
                    let tx = events.clone();
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(stdout).lines();
                        while let Ok(Some(line)) = lines.next_line().await {
                            if let Ok(msg) = serde_json::from_str::<Value>(&line) {
                                let _ = tx.send(msg);
                            }
                        }
                    });
                    self.darwin = Some(DarwinHelper { child, stdin });
                }
            }
            if let Some(h) = self.darwin.as_mut()
                && let Ok(mut line) = serde_json::to_vec(&cmd)
            {
                line.push(b'\n');
                let ok = h.stdin.write_all(&line).await.is_ok() && h.stdin.flush().await.is_ok();
                if !ok {
                    if let Some(mut dead) = self.darwin.take() {
                        let _ = dead.child.kill().await;
                    }
                }
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let _ = (cmd, events);
        }
    }

    pub async fn shutdown(&mut self) {
        #[cfg(target_os = "windows")]
        if let Some(client) = self.win.take() {
            client.shutdown();
        }
        #[cfg(target_os = "macos")]
        if let Some(mut h) = self.darwin.take() {
            use tokio::io::AsyncWriteExt;
            let _ = h.stdin.shutdown().await;
            let _ = h.child.kill().await;
        }
    }
}
