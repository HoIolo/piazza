use cpui::Waker;
use serde_json::{Value, json};

use crate::{
    chat::Chat,
    protocol::{Model, SessionState, command},
};

impl Chat {
    pub fn switch_or_connect(&mut self, cwd: String, session: Option<String>, waker: Waker) {
        if !self.is_ephemeral()
            && self.connected
            && self.worker.is_some()
            && self.cwd == cwd
            && !self.busy()
        {
            if let Some(path) = self.session_file.as_ref() {
                if let Some(pos) = self.ui.history.reading_position() {
                    self.history_positions.insert(path.clone(), pos);
                } else {
                    self.history_positions.remove(path);
                }
            }
            let pos = session
                .as_ref()
                .and_then(|path| self.history_positions.get(path))
                .copied();
            let req = match &session {
                Some(path) => json!({
                    "type": "switch_session",
                    "id": "switch_session",
                    "sessionPath": path,
                }),
                None => command("new_session"),
            };
            if self.send(req) {
                self.messages.clear();
                self.timeline_content = None;
                self.stream.clear();
                self.thinking_stream.clear();
                self.requests.clear();
                (
                    self.error,
                    self.tool,
                    self.prompt,
                    self.generating,
                    self.stop_armed_at,
                    self.exported_html,
                    self.session_file,
                    self.session_name,
                ) = Default::default();
                self.session = session.clone();
                self.ui = Default::default();
                self.ui.history.restore(pos);
                self.loading_history = session.is_some();
                return;
            }
        }
        self.connect(cwd, session, waker);
    }

    pub(super) fn on_session_switched(&mut self, data: &Value) {
        self.loading_history = false;
        if data["cancelled"].as_bool() == Some(true) {
            return;
        }
        self.sync_thinking_state();
        self.send(command("get_session_stats"));
        self.load_history();
    }

    pub(super) fn update_state(&mut self, state: SessionState) {
        self.connected = true;
        (self.session_file, self.session_name) = (state.session_file, state.session_name);
        self.thinking_level = state.thinking_level.unwrap_or_else(|| "medium".into());
        self.model = state.model.map(|m| self.with_saved_window(m));
        self.model_choice.clone_from(&self.model);
        self.choose_default_model();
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
        if !self.connected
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
            (self.stream.clear(), self.thinking_stream.clear());
        }
    }

    pub(super) fn update_model(&mut self, model: Model) {
        let model = self.with_saved_window(model);
        let (p, id) = (model.provider.clone(), model.id.clone());
        (self.model_choice, self.model) = (Some(model.clone()), Some(model));
        self.sync_compaction_for_model(&p, &id);
        self.sync_thinking_state();
    }
}
