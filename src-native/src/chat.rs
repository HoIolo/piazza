use std::collections::{HashMap, VecDeque};

use cpui::Waker;

use crate::{
    context_window,
    mention_search::MentionSearch,
    protocol::{self, Message, Model, PiCommand, Request},
    worker::Worker,
};

#[derive(Default)]
pub struct Chat {
    pub(super) worker: Option<Worker>,
    pub messages: Vec<Message>,
    pub model: Option<Model>,
    pub model_choice: Option<Model>,
    pub models: Vec<(Option<Model>, Model)>,
    pub commands: Vec<PiCommand>,
    pub draft: String,
    pub images: crate::compose_images::Images,
    pub error: Option<String>,
    pub stream: String,
    pub thinking_stream: String,
    pub thinking_level: String,
    pub thinking_levels: Vec<String>,
    pub tool: Option<String>,
    pub stop_armed_at: Option<std::time::Instant>,
    pub picker_models_view: bool,
    pub attach_open: bool,
    pub attach_query: String,
    pub slash_index: usize,
    pub slash_dismissed: Option<String>,
    pub slash_last_draft: String,
    pub mention_dismissed: Option<String>,
    pub focus_draft_end: bool,
    pub mention_search: MentionSearch,
    pub context_windows: HashMap<String, u64>,
    pub context_usage: Option<(u64, u64)>,
    pub session_file: Option<String>,
    pub session_name: Option<String>,
    pub exported_html: Option<String>,
    pub requests: VecDeque<Request>,
    pub request_text: String,
    pub connected: bool,
    pub loading_history: bool,
    pub ui: crate::chat_ui::UiState,
    pub(crate) timeline_content: Option<crate::timeline::TimelineContent>,
    pub(super) history_positions: HashMap<String, crate::timeline_window::ReadingPosition>,
    pub(super) prompt: Option<String>,
    pub(super) prompt_images: Vec<crate::chat_ui::types::MessageImage>,
    pub(super) generating: bool,
    pub(crate) refreshing_projects: bool,
    pub(super) cwd: String,
    pub(super) session: Option<String>,
    ephemeral: bool,
}

impl Chat {
    pub fn connect(&mut self, cwd: String, session: Option<String>, waker: Waker) {
        let (draft, images) = if self.matches(&cwd, session.as_deref()) {
            (
                std::mem::take(&mut self.draft),
                std::mem::take(&mut self.images),
            )
        } else {
            Default::default()
        };
        let ephemeral = self.ephemeral;
        if !ephemeral && let Some(path) = self.session_file.as_ref() {
            if let Some(position) = self.ui.history.reading_position() {
                self.history_positions.insert(path.clone(), position);
            } else {
                self.history_positions.remove(path);
            }
        }
        let history_positions = std::mem::take(&mut self.history_positions);
        let position = session
            .as_ref()
            .and_then(|path| history_positions.get(path))
            .copied();
        *self = Self {
            draft,
            images,
            ephemeral,
            history_positions,
            context_windows: context_window::read_saved_windows(),
            cwd: cwd.clone(),
            session: session.clone(),
            ..Self::default()
        };
        self.ui.history.restore(position);
        match Worker::start(cwd, session, ephemeral, waker) {
            Ok(worker) => {
                self.worker = Some(worker);
                self.send(protocol::command("get_state"));
                self.send(protocol::command("get_available_models"));
                self.send(protocol::command("get_available_thinking_levels"));
                self.send(protocol::command("get_commands"));
                self.send(protocol::command("get_session_stats"));
                self.load_history();
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub fn side() -> Self {
        Self {
            ephemeral: true,
            ..Self::default()
        }
    }

    pub fn current_context_window(&self) -> Option<u64> {
        let model = self.model.as_ref()?;
        let key = context_window::model_key(&model.provider, &model.id);
        self.context_windows
            .get(&key)
            .copied()
            .or_else(|| self.context_usage.map(|(_, w)| w).filter(|&w| w > 0))
            .or(Some(model.context_window))
    }

    pub(super) fn with_saved_window(&self, mut model: Model) -> Model {
        let key = context_window::model_key(&model.provider, &model.id);
        if let Some(&saved) = self.context_windows.get(&key) {
            model.context_window = saved;
        }
        model
    }

    pub(super) fn update_stats(&mut self, data: &serde_json::Value) {
        let u = &data["contextUsage"];
        if let (Some(t), Some(w)) = (u["tokens"].as_u64(), u["contextWindow"].as_u64()) {
            self.context_usage = Some((t, w));
        }
    }

    pub fn matches(&self, cwd: &str, session: Option<&str>) -> bool {
        self.cwd == cwd
            && (self.session.as_deref() == session
                || matches!(session, Some(path) if self.session_file.as_deref() == Some(path)))
    }

    pub fn poll(&mut self) -> bool {
        while let Some(event) = self.worker.as_ref().and_then(Worker::next) {
            self.handle(event);
        }
        std::mem::take(&mut self.refreshing_projects)
    }

    pub fn busy(&self) -> bool {
        self.generating || self.prompt.is_some()
    }

    pub fn is_ephemeral(&self) -> bool {
        self.ephemeral
    }

    pub fn connecting(&self) -> bool {
        self.worker.is_some() && !self.connected
    }
}
