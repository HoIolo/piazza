use super::{
    Workbench,
    service::{Action, Service},
};
use crate::{
    orchestration::{chat_store::Message, model::ModelRef},
    protocol::Model,
};
use cpui::Ui;
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, TryRecvError},
    },
    time::{SystemTime, UNIX_EPOCH},
};

impl Workbench {
    pub(super) fn sync(&mut self, ui: &mut Ui<'_>) {
        if self.service.is_none() && self.error.is_none() {
            match Service::start(ui.waker()) {
                Ok(service) => self.service = Some(service),
                Err(error) => self.error = Some(error),
            }
        }
        match self.incoming.as_ref().map(Receiver::try_recv) {
            Some(Ok(result)) => {
                self.incoming = None;
                match result {
                    Ok(mut snapshot) => {
                        self.pending_prompt = None;
                        if snapshot.patch.is_some() {
                            ui.open_dialog("task-patch");
                        } else {
                            snapshot.patch = self.snapshot.patch.take();
                        }
                        self.snapshot = snapshot;
                    }
                    Err(error) => self.failed(error),
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.incoming = None;
                self.failed("任务工作台连接已断开。".into());
            }
            _ => {}
        }
        if self.incoming.is_none() && self.service.as_ref().is_some_and(Service::changed) {
            self.request(ui, Action::Refresh);
        }
    }

    pub(super) fn request(&mut self, ui: &Ui<'_>, action: Action) {
        if self.incoming.is_none() {
            if let Some(service) = &self.service {
                self.error = None;
                self.incoming = Some(service.request(
                    action,
                    self.cwd.clone(),
                    self.selected.clone(),
                    ui.waker(),
                ));
            }
        }
    }

    pub(super) fn send(&mut self, model: &Model) -> Action {
        if self.selected.is_empty() {
            self.selected = key();
        }
        let text = std::mem::take(&mut self.draft);
        self.pending_prompt = Some(text.clone());
        Action::Send(Message {
            chat_id: self.selected.clone(),
            request_id: key(),
            workspace: self.cwd.clone(),
            text,
            model: ModelRef {
                provider: model.provider.clone(),
                id: model.id.clone(),
            },
            target_task_id: self.target,
        })
    }

    fn failed(&mut self, error: String) {
        if let Some(pending) = self.pending_prompt.take() {
            if self.draft.is_empty() {
                self.draft = pending;
            }
        }
        self.error = Some(error);
    }
}

fn key() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "{}-{now:x}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}
