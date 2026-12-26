use crate::{chat::Chat, protocol::History};
use serde_json::Value;

impl Chat {
    pub(super) fn handle_history(&mut self, data: Value) -> serde_json::Result<()> {
        if data["unchanged"] != true {
            self.update_history(serde_json::from_value(data)?);
            self.finish_cached_open();
            return Ok(());
        }
        self.loading_history = false;
        match self.history_token.as_deref() {
            Some(token) if data["revision"].as_str() == Some(token) => self.finish_cached_open(),
            Some(_) => {
                self.history_token = None;
                self.load_history();
            }
            None => self.closed("会话历史版本无效，请重新加载。".into()),
        }
        Ok(())
    }

    fn update_history(&mut self, page: History) {
        self.finish_preview();
        self.loading_history = false;
        self.history_token = page.revision;
        self.history_images = Default::default();
        self.history_bytes = crate::session_views::history_bytes(&page.messages);
        self.messages = page.messages;
        self.ui.history_revision = self.ui.history_revision.wrapping_add(1);
        if !self.messages.is_empty() && !self.is_ephemeral() {
            self.session_persisted = true;
        }
        self.timeline_content = None;
        if !self.busy() {
            self.stream.clear();
            self.thinking_stream.clear();
            self.ui.paused = crate::chat_ui::exchange_tools::was_paused(&self.messages);
        }
    }

    pub(super) fn accept_prompt(&mut self, data: &Value) {
        self.generating = data["disposition"].as_str() != Some("handled");
        if !self.generating {
            self.finish_turn(false);
        }
    }

    pub(super) fn finish_turn(&mut self, aborted: bool) {
        if !self.busy() && !self.ui.compacting {
            return;
        }
        (self.generating, self.prompt, self.tool) = (false, None, None);
        self.prompt_images.clear();
        self.refreshing_projects = true;
        self.thinking_stream.clear();
        self.requests.clear();
        let paused = aborted || crate::chat_ui::exchange_tools::was_paused(&self.ui.live_rounds);
        if !self.ephemeral {
            self.turn_diff.end_turn(&self.cwd, self.waker.clone());
        }
        self.ui.finish_turn(paused);
        self.send(crate::protocol::command("get_state"));
        self.send(crate::protocol::command("get_session_stats"));
        self.load_history();
    }

    pub(crate) fn closed(&mut self, error: String) {
        self.preview = Default::default();
        self.retire_worker();
        self.pending_send = None;
        self.cached_open = false;
        self.sleeping = false;
        self.waking_from_sleep = false;
        self.wake_prompt = None;
        self.wake_commands.clear();
        self.wake_resume = false;
        self.switching = None;
        (self.connected, self.loading_history, self.generating) = (false, false, false);
        self.ui.pending_edit_prompt = None;
        self.ui.pending_fork_user = None;
        self.requests.clear();
        self.turn_diff.clear();
        self.ui.finish_turn(false);
        self.restore_prompt();
        self.error = Some(error);
    }
}
