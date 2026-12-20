use super::{
    Workbench,
    service::{Action, Service},
};
use crate::{
    orchestration::{
        chat_store::Message,
        model::{ModelRef, normalize_thinking_level},
    },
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
                self.incoming_is_refresh = false;
                match result {
                    Ok(mut snapshot) => {
                        self.pending_prompt = None;
                        if let Some(note) = snapshot.notice.take() {
                            self.notice = Some(note);
                        }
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
                self.incoming_is_refresh = false;
                self.failed("任务工作台连接已断开。".into());
            }
            _ => {}
        }
        if let Some(live) = self
            .service
            .as_ref()
            .and_then(|service| service.poll_live(&self.selected))
        {
            self.snapshot.live = live;
        }
        if self.incoming.is_none() {
            if let Some(next) = self.pending_actions.pop_front() {
                self.dispatch(ui, next);
            } else if self.service.as_ref().is_some_and(Service::changed) {
                self.dispatch(ui, Action::Refresh);
            }
        }
    }

    /// Lightweight background poll so the Attention Inbox badge stays live even in Dev Chat mode.
    pub fn poll_background(&mut self, ui: &mut Ui<'_>, cwd: &str) {
        #[cfg(test)]
        if self.offline {
            return;
        }
        if self.service.is_none() {
            return;
        }
        if !cwd.is_empty() && self.cwd != cwd {
            self.cwd = cwd.into();
        }
        self.sync(ui);
    }

    pub(super) fn request(&mut self, ui: &Ui<'_>, action: Action) {
        if self.incoming.is_some() {
            if matches!(action, Action::Refresh) {
                if !self
                    .pending_actions
                    .iter()
                    .any(|queued| matches!(queued, Action::Refresh))
                {
                    self.pending_actions.push_back(action);
                }
            } else {
                self.pending_actions.push_back(action);
            }
            return;
        }
        self.dispatch(ui, action);
    }

    fn dispatch(&mut self, ui: &Ui<'_>, action: Action) {
        if let Some(service) = &self.service {
            let is_refresh = matches!(action, Action::Refresh);
            if !is_refresh {
                self.error = None;
                self.notice = None;
            }
            self.incoming_is_refresh = is_refresh;
            self.incoming = Some(service.request(
                action,
                self.cwd.clone(),
                self.selected.clone(),
                ui.waker(),
            ));
        }
    }

    pub(super) fn send(&mut self, model: &Model, thinking_level: &str) -> Action {
        if self.selected.is_empty() {
            self.selected = key();
        }
        let workspace = self
            .snapshot
            .chats
            .iter()
            .find(|c| c.id == self.selected && !c.workspace.is_empty())
            .map(|c| c.workspace.clone())
            .unwrap_or_else(|| self.cwd.clone());
        let text = std::mem::take(&mut self.draft);
        self.pending_prompt = Some(text.clone());
        Action::Send(Message {
            chat_id: self.selected.clone(),
            request_id: key(),
            workspace,
            text,
            model: ModelRef {
                provider: model.provider.clone(),
                id: model.id.clone(),
                thinking_level: normalize_thinking_level(thinking_level),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchestration::chat_store::Chat;

    fn sample_model() -> Model {
        Model {
            provider: "magpie".into(),
            id: "DeepSeek Flash".into(),
            name: "DeepSeek Flash".into(),
            context_window: 200_000,
        }
    }

    #[test]
    fn send_preserves_existing_chat_workspace_even_after_cwd_drift() {
        let mut wb = Workbench::default();
        wb.cwd = "C:\\Users\\admin\\Desktop\\piazza".into();
        wb.selected = "chat-desktop-1".into();
        wb.draft = "继续排查".into();
        wb.snapshot.chats.push(Chat {
            id: "chat-desktop-1".into(),
            workspace: "C:\\Users\\admin\\Desktop".into(),
            title: "C 盘排查".into(),
        });

        let Action::Send(msg) = wb.send(&sample_model(), "max") else {
            panic!("expected Action::Send");
        };
        assert_eq!(msg.workspace, "C:\\Users\\admin\\Desktop");
        assert_eq!(msg.model.thinking_level.as_deref(), Some("max"));
        assert!(wb.draft.is_empty());
        assert_eq!(wb.pending_prompt.as_deref(), Some("继续排查"));
    }

    #[test]
    fn failed_send_restores_unsent_draft_without_data_loss() {
        let mut wb = Workbench::default();
        wb.cwd = "C:\\Users\\admin\\Desktop".into();
        wb.draft = "重要草稿内容".into();
        let _ = wb.send(&sample_model(), "high");
        assert!(wb.draft.is_empty());
        wb.failed("模拟失败".into());
        assert_eq!(wb.draft, "重要草稿内容");
        assert_eq!(wb.error.as_deref(), Some("模拟失败"));
    }

    #[test]
    fn background_refresh_does_not_mark_user_busy_and_choose_clears_stale_refreshes() {
        let mut wb = Workbench::default();
        let (_tx, rx) = std::sync::mpsc::channel();
        wb.incoming = Some(rx);
        wb.incoming_is_refresh = true;
        assert!(!wb.is_user_busy());

        wb.incoming_is_refresh = false;
        assert!(wb.is_user_busy());

        wb.pending_actions.push_back(Action::Refresh);
        wb.pending_actions.push_back(Action::Approve(7));
        wb.choose("chat-2".into());
        assert!(wb.incoming.is_none());
        assert!(!wb.incoming_is_refresh);
        assert_eq!(wb.pending_actions.len(), 1);
        assert!(matches!(wb.pending_actions[0], Action::Approve(7)));
    }
}
