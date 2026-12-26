use serde_json::{Value, json};

use crate::{
    chat::Chat,
    protocol::{Event, Model, SessionState, command},
};

#[derive(Clone, Copy)]
pub(crate) enum Switch {
    Requested,
    AfterSwitch,
    AfterHistory,
}

impl Chat {
    pub(crate) fn request_switch(&mut self) {
        let req = match &self.session {
            Some(path) => json!({
                "type": "switch_session",
                "id": "switch_session",
                "sessionPath": path,
                "ifRevision": self.history_token,
            }),
            None => command("new_session"),
        };
        if self.send(req) {
            self.switching = Some(Switch::Requested);
            self.loading_history = true;
        } else {
            self.closed("切换会话失败，请重试。".into());
        }
    }

    // Pi can process RPC commands concurrently. Serialize session changes and
    // discard superseded responses, keeping only the latest requested path.
    pub(crate) fn skip_superseded(&mut self, event: &Event) -> bool {
        let Some(wait) = self.switching else {
            return false;
        };
        let Event::Response { command, .. } = event else {
            return !matches!(event, Event::Closed(_) | Event::Request(_));
        };
        let switched = matches!(command.as_str(), "switch_session" | "new_session");
        match wait {
            Switch::Requested => return !switched,
            Switch::AfterSwitch if switched => self.request_switch(),
            Switch::AfterHistory if command == "get_native_history" => self.request_switch(),
            _ => {}
        }
        true
    }

    pub(super) fn on_session_switched(&mut self, data: &Value) {
        self.switching = None;
        self.loading_history = false;
        if data["cancelled"].as_bool() == Some(true) {
            self.closed("切换会话已取消，请重试。".into());
            return;
        }
        self.sync_thinking_state();
        if self.models.is_empty() {
            self.send(command("get_available_models"));
        }
        if self.commands.is_empty() {
            self.send(command("get_commands"));
        }
        self.send(command("get_session_stats"));
        self.load_history();
        self.request_swarm_view();
    }

    pub(super) fn update_state(&mut self, state: SessionState) {
        if !self.connected
            && let Some(path) = self.session.as_deref()
            && !state
                .session_file
                .as_deref()
                .is_some_and(|file| crate::chat::same_path(path, file))
        {
            self.closed("后台会话与所选会话不一致，请重试。".into());
            return;
        }
        self.connected = true;
        self.sleeping = false;
        (self.session_file, self.session_name) = (state.session_file, state.session_name);
        if !self.wake_commands.iter().any(|c| c["type"].as_str() == Some("set_thinking_level")) {
            self.thinking_level = state.thinking_level.unwrap_or_else(|| "medium".into());
        }
        if !self.has_queued_model_change() {
            self.model = state.model.map(|m| self.with_saved_window(m));
            self.model_choice.clone_from(&self.model);
        }
        if self.model.is_some() && self.worker.is_some() {
            self.send(command("get_context_policy"));
        }
        self.choose_default_model();
        self.finish_cached_open();
        if self.model.is_some() && self.thinking_levels.is_empty() {
            self.send(command("get_available_thinking_levels"));
        }
    }

    pub(super) fn sync_thinking_state(&mut self) {
        self.send(command("get_state"));
        self.send(command("get_available_thinking_levels"));
    }

    pub(super) fn choose_default_model(&mut self) {
        if self.connected
            && self.model_choice.is_none()
            && let Some((choice, _)) = self.models.first()
        {
            self.model_choice.clone_from(choice);
            self.change_model();
        }
    }

    pub fn resume(&mut self) {
        if self.sleeping || self.waking_from_sleep {
            if (!self.loading_history || self.waking_from_sleep)
                && !self.busy()
                && self.ui.paused
                && self.prompt.is_none()
                && self.requests.is_empty()
            {
                self.wake_resume = true;
                if self.sleeping {
                    let _ = self.wake_worker();
                }
            }
            return;
        }
        if !self.connected
            || self.loading_history
            || self.busy()
            || !self.ui.paused
            || self.prompt.is_some()
            || !self.requests.is_empty()
        {
            return;
        }
        let req = json!({
            "type": "prompt",
            "id": "prompt",
            "message": "/piazza-resume-session",
        });
        if self.send(req) {
            (self.error, self.generating, self.tool) = (None, true, None);
            self.ui.start_turn();
            if !self.ephemeral
                && let Some(turn_key) = self.ui.turn_started_ms
            {
                self.turn_diff
                    .begin_turn(&self.cwd, turn_key, self.waker.clone());
            }
            (self.stream.clear(), self.thinking_stream.clear());
        }
    }

    pub(super) fn update_model(&mut self, model: Model) {
        let model = self.with_saved_window(model);
        self.context_policy = None;
        if let Some((_, window)) = &mut self.context_usage {
            *window = model.context_window;
        }
        (self.model_choice, self.model) = (Some(model.clone()), Some(model));
        self.sync_thinking_state();
        self.send(command("get_session_stats"));
    }
}
