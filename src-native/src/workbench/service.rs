#[path = "queries.rs"]
mod queries;

use crate::{
    orchestration::{
        self as core, Host,
        chat_store::{Chat, Message, Turn},
        domain::{
            ActiveTicketSummary, AttentionItem, SourceInput, SourceRecord, WorkspacePolicy,
        },
        live_reply::{self, LiveReply},
        model::RunSnapshot,
        profiles::{AgentProfile, AgentProfileInput},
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
    ApproveTask(i64, i64),
    AnswerTask(i64, i64, String),
    AcceptReview(i64, i64),
    ApplyPatch(i64, i64, i64),
    CreateBranch(i64, i64, i64),
    Cancel(i64, i64),
    Retry(i64, i64, i64),
    Test(i64, i64, i64),
    Patch(i64, i64, i64),
    SetPolicy(WorkspacePolicy),
    UpsertSource(SourceInput),
    DeleteSource(i64),
    SaveProfile(Option<String>, AgentProfileInput),
    DeleteProfile(Option<String>, String, String),
}

#[derive(Default)]
pub struct Snapshot {
    pub chats: Vec<Chat>,
    pub turns: Vec<Turn>,
    pub runs: Vec<RunSnapshot>,
    pub live: Vec<LiveReply>,
    pub patch: Option<String>,
    pub attention: Vec<AttentionItem>,
    pub active: Vec<ActiveTicketSummary>,
    pub policy: Option<WorkspacePolicy>,
    pub sources: Vec<SourceRecord>,
    pub profiles: Vec<AgentProfile>,
    pub notice: Option<String>,
}

pub struct Service {
    runtime: Option<tokio::runtime::Runtime>,
    host: Host,
    dirty: Arc<AtomicBool>,
    live_dirty: Arc<AtomicBool>,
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
        let live_dirty = Arc::new(AtomicBool::new(false));
        let sync = dirty.clone();
        let sync_live = live_dirty.clone();
        let host = Host::new(pi, move |event, _| {
            if event == "super-agent://live-reply" {
                if !sync_live.swap(true, Ordering::Relaxed) {
                    waker.wake();
                }
            } else if !sync.swap(true, Ordering::Relaxed) {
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
            live_dirty,
        })
    }

    pub fn changed(&self) -> bool {
        self.dirty.swap(false, Ordering::Relaxed)
    }

    pub fn poll_live(&self, chat_id: &str) -> Option<Vec<LiveReply>> {
        if !self.live_dirty.swap(false, Ordering::Relaxed) {
            return None;
        }
        live_reply::super_agent_live_replies(&self.host, chat_id.to_owned()).ok()
    }

    pub fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::Relaxed);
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
                    Ok((patch, notice)) => {
                        queries::snapshot(host, cwd, selected, patch, notice).await
                    }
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
