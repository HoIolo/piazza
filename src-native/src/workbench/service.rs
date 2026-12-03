#[path = "queries.rs"]
mod queries;

use crate::{
    orchestration::{
        self as core, Host,
        chat_store::{Chat, Message, Turn},
        live_reply::LiveReply,
        model::RunSnapshot,
    },
    pi_runtime_command::Runtime as PiRuntime,
    worker_process,
};
use cpui::Waker;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver},
};

pub enum Action {
    Refresh,
    Send(Message),
    Approve(i64),
    Cancel(i64, i64),
    Retry(i64, i64, i64),
    Test(i64, i64, i64),
    Patch(i64, i64, i64),
}

#[derive(Default)]
pub struct Snapshot {
    pub chats: Vec<Chat>,
    pub turns: Vec<Turn>,
    pub runs: Vec<RunSnapshot>,
    pub live: Vec<LiveReply>,
    pub patch: Option<String>,
}

pub struct Service {
    runtime: Option<tokio::runtime::Runtime>,
    host: Host,
    dirty: Arc<AtomicBool>,
}

impl Service {
    pub fn start(waker: Waker) -> Result<Self, String> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        let pi = PiRuntime::from_directory(worker_process::runtime_path()?)?;
        let dirty = Arc::new(AtomicBool::new(true));
        let sync = dirty.clone();
        let host = Host::new(pi, move |_, _| {
            if !sync.swap(true, Ordering::Relaxed) {
                waker.wake();
            }
        });
        runtime.block_on(async {
            core::start(host.clone());
        });
        Ok(Self {
            runtime: Some(runtime),
            host,
            dirty,
        })
    }

    pub fn changed(&self) -> bool {
        self.dirty.swap(false, Ordering::Relaxed)
    }

    pub fn request(
        &self,
        action: Action,
        cwd: String,
        selected: String,
        wake: Waker,
    ) -> Receiver<Result<Snapshot, String>> {
        let (send, receive) = mpsc::channel();
        let host = self.host.clone();
        if let Some(runtime) = &self.runtime {
            runtime.spawn(async move {
                let response = match queries::execute(&host, action).await {
                    Ok(patch) => queries::snapshot(host, cwd, selected, patch).await,
                    Err(error) => Err(error),
                };
                let _ = send.send(response);
                wake.wake();
            });
        }
        receive
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

#[cfg(test)]
#[path = "service_smoke.rs"]
mod smoke;
