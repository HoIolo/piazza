use std::collections::{HashMap, VecDeque};

use crate::{
    context_window,
    mention_search::MentionSearch,
    protocol::{Message, Model, PiCommand, Request},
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
    pub session_refs: Vec<crate::composer_session_refs::SessionRef>,
    pub error: Option<String>,
    pub stream: String,
    pub thinking_stream: String,
    pub thinking_level: String,
    pub thinking_levels: Vec<String>,
    pub tool: Option<String>,
    pub stop_armed_at: Option<std::time::Instant>,
    pub picker_models_view: bool,
    pub picker_query: String,
    pub picker_provider: Option<String>,
    pub attach_open: bool,
    pub attach_query: String,
    pub slash_index: usize,
    pub slash_dismissed: Option<String>,
    pub slash_last_draft: String,
    pub mention_index: usize,
    pub mention_dismissed: Option<String>,
    pub mention_last_draft: String,
    pub focus_draft_end: bool,
    pub mention_search: MentionSearch,
    pub context_windows: HashMap<String, u64>,
    pub context_policy: Option<context_window::Policy>,
    pub context_usage: Option<(u64, u64)>,
    pub session_file: Option<String>,
    pub session_name: Option<String>,
    pub exported_html: Option<String>,
    pub requests: VecDeque<Request>,
    pub request_text: String,
    pub connected: bool,
    pub(crate) sleeping: bool,
    pub(crate) waking_from_sleep: bool,
    pub loading_history: bool,
    pub(crate) history_token: Option<String>,
    pub(crate) preview: crate::history_preview::Preview,
    pub(crate) cached_open: bool,
    pub(crate) pending_send: Option<crate::resume_send::PendingSend>,
    pub(crate) wake_prompt: Option<crate::chat_sleep::WakePrompt>,
    pub(crate) wake_commands: VecDeque<serde_json::Value>,
    pub(crate) wake_resume: bool,
    pub(crate) last_activity: Option<std::time::Instant>,
    pub(crate) history_images: crate::history_images::HistoryImages,
    pub(crate) history_bytes: usize,
    pub(crate) switching: Option<crate::chat_sync::Switch>,
    pub ui: crate::chat_ui::UiState,
    pub swarm: crate::swarm::SwarmState,
    pub(crate) turn_diff: crate::turn_diff::TurnDiffTracker,
    pub(crate) waker: Option<cpui::Waker>,
    pub(crate) timeline_content: Option<crate::timeline::TimelineContent>,
    pub(super) history_positions: HashMap<String, crate::timeline_window::ReadingPosition>,
    pub(super) prompt: Option<String>,
    pub(super) prompt_images: Vec<crate::chat_ui::types::MessageImage>,
    pub(super) generating: bool,
    pub(crate) refreshing_projects: bool,
    pub(crate) session_persisted: bool,
    pub(super) cwd: String,
    pub(super) session: Option<String>,
    pub(crate) ephemeral: bool,
}

impl Chat {
    pub(crate) fn session_path(&self) -> Option<&str> {
        self.session_file.as_deref().or(self.session.as_deref())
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
        // Usage describes the previous response, which may belong to another model.
        self.active_context_policy()
            .map(|policy| policy.context_window)
            .or_else(|| self.context_windows.get(&key).copied())
            .or((model.context_window > 0).then_some(model.context_window))
    }

    pub fn active_context_policy(&self) -> Option<&context_window::Policy> {
        let model = self.model.as_ref()?;
        self.context_policy.as_ref().filter(|p| {
            p.provider == model.provider && p.model_id == model.id && p.context_window > 0
        })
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
        let Some(w) = u["contextWindow"].as_u64() else {
            return;
        };
        if let Some(t) = u["tokens"].as_u64() {
            // Avoid clobbering live mid-turn usage with a stale 0 from initial connect.
            if t == 0 && self.busy() && self.context_usage.is_some_and(|(cur, _)| cur > 0) {
                return;
            }
            self.context_usage = Some((t, w));
        } else if u["tokens"].is_null() && !self.busy() {
            self.context_usage = None;
        }
    }

    pub fn matches(&self, cwd: &str, session: Option<&str>) -> bool {
        same_path(&self.cwd, cwd)
            && match session {
                Some(path) => self.session_path().is_some_and(|p| same_path(p, path)),
                None => self.session.is_none(),
            }
    }

    pub fn poll(&mut self) -> bool {
        while let Some(event) = self.worker.as_ref().and_then(Worker::next) {
            self.handle(event);
        }
        if let Some((turn_key, delta)) = self.turn_diff.poll() {
            self.ui.record_turn_file_changes(turn_key, delta);
        }
        self.poll_preview();
        std::mem::take(&mut self.refreshing_projects)
    }

    pub fn busy(&self) -> bool {
        self.generating || self.prompt.is_some()
    }

    pub fn has_pending_work(&self) -> bool {
        self.busy()
            || self.pending_send.is_some()
            || self.wake_prompt.is_some()
            || self.ui.compacting
            || !self.requests.is_empty()
            || self.ui.pending_edit_prompt.is_some()
            || self.ui.pending_fork_user.is_some()
            || self
                .swarm
                .view
                .as_ref()
                .is_some_and(|v| v.phase == crate::swarm::model::SwarmPhase::Running)
    }

    pub fn has_worker(&self) -> bool {
        self.worker.is_some()
    }

    pub fn is_ephemeral(&self) -> bool {
        self.ephemeral
    }

    pub fn connecting(&self) -> bool {
        self.worker.is_some() && !self.connected
    }
}

pub(crate) fn same_path(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    #[cfg(windows)]
    {
        let norm = |s: &str| s.strip_prefix(r"\\?\").unwrap_or(s).replace('/', "\\");
        norm(a).eq_ignore_ascii_case(&norm(b))
    }
    #[cfg(not(windows))]
    {
        false
    }
}
