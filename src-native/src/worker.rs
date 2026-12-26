use std::{
    sync::mpsc::{self, Receiver},
    thread::{self, JoinHandle},
};

use cpui::Waker;
use serde_json::Value;
use tokio::sync::{mpsc as async_mpsc, oneshot};

use crate::{
    protocol::Event,
    worker_process::{self, Mode},
};

pub struct Worker {
    commands: async_mpsc::Sender<Value>,
    events: Receiver<Event>,
    shutdown: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    #[cfg(test)]
    pub(crate) fn recording() -> (Self, async_mpsc::Receiver<Value>) {
        let (commands, inbox) = async_mpsc::channel(16);
        let (_, events) = mpsc::channel();
        let worker = Self {
            commands,
            events,
            shutdown: None,
            thread: None,
        };
        (worker, inbox)
    }

    pub fn start(
        cwd: String,
        session: Option<String>,
        ephemeral: bool,
        waker: Waker,
    ) -> Result<Self, String> {
        Self::start_with_model(cwd, session, ephemeral, None, waker)
    }

    pub fn start_with_model(
        cwd: String,
        session: Option<String>,
        ephemeral: bool,
        model: Option<(String, String)>,
        waker: Waker,
    ) -> Result<Self, String> {
        let mode = if ephemeral {
            Mode::Ephemeral
        } else {
            Mode::Chat
        };
        Self::launch(cwd, session, model, mode, waker)
    }

    pub fn start_accounts(waker: Waker) -> Result<Self, String> {
        Self::launch(String::new(), None, None, Mode::Accounts, waker)
    }

    fn launch(
        cwd: String,
        session: Option<String>,
        model: Option<(String, String)>,
        mode: Mode,
        waker: Waker,
    ) -> Result<Self, String> {
        let (commands, inbox) = async_mpsc::channel(32);
        let (send_event, events) = mpsc::channel();
        let (shutdown, stop) = oneshot::channel();
        let thread = thread::Builder::new()
            .name("piazza-pi".into())
            .spawn(move || {
                let publish = |event| {
                    if send_event.send(event).is_ok() {
                        waker.wake();
                    }
                };
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| error.to_string())
                    .and_then(|runtime| {
                        runtime.block_on(worker_process::run(
                            cwd, session, model, mode, inbox, stop, &publish,
                        ))
                    });
                if let Err(error) = result {
                    publish(Event::Closed(error));
                }
            })
            .map_err(|error| format!("启动 Pi 线程失败：{error}"))?;
        Ok(Self {
            commands,
            events,
            shutdown: Some(shutdown),
            thread: Some(thread),
        })
    }

    pub fn send(&self, command: Value) -> Result<(), String> {
        self.commands
            .try_send(command)
            .map_err(|error| format!("发送 Pi 命令失败：{error}"))
    }

    pub fn next(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    // A retired session has its own event channel. Let the worker consume the
    // shutdown signal without blocking the UI on an in-flight JSON decode.
    pub(crate) fn retire(mut self) {
        self.thread.take();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
