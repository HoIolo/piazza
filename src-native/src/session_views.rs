use std::{collections::VecDeque, mem, mem::size_of_val};

use crate::{
    chat::{Chat, same_path},
    chat_ui::UiState,
    compose_images::Images,
    protocol::{Message, Model},
    timeline::TimelineContent,
};

const KEEP: usize = 8;
const BUDGET: usize = 64 * 1024 * 1024;
const IDLE_KEEP: usize = 2;
const IDLE_BUDGET: usize = 8 * 1024 * 1024;

#[cfg(test)]
#[path = "session_views_tests.rs"]
mod tests;

#[derive(Default)]
pub(crate) struct RecentViews(VecDeque<View>);

pub(crate) struct View {
    cwd: String,
    path: String,
    messages: Vec<Message>,
    revision: Option<String>,
    bytes: usize,
    timeline: Option<TimelineContent>,
    ui: UiState,
    draft: String,
    images: Images,
    session_refs: Vec<crate::composer_session_refs::SessionRef>,
    model: Option<Model>,
    thinking_level: String,
    context_usage: Option<(u64, u64)>,
}

impl RecentViews {
    pub fn forget(&mut self, path: &str) {
        self.0.retain(|v| !same_path(&v.path, path));
    }

    pub fn take(&mut self, cwd: &str, path: Option<&str>) -> Option<View> {
        let path = path?;
        let index = self
            .0
            .iter()
            .position(|v| same_path(&v.cwd, cwd) && same_path(&v.path, path))?;
        self.0.remove(index)
    }

    pub fn save(&mut self, chat: &mut Chat) {
        if chat.is_ephemeral() || chat.has_pending_work() || !chat.session_persisted {
            return;
        }
        let Some(path) = chat.session_path().map(str::to_owned) else {
            return;
        };
        self.forget(&path);
        if chat.messages.is_empty()
            && chat.draft.is_empty()
            && !chat.images.has_images()
            && chat.session_refs.is_empty()
        {
            return;
        }
        let mut view = View::detach(chat, path);
        if view.weight() > BUDGET {
            // Preserve the draft even if the transcript alone is too large.
            view.messages = Vec::new();
            view.timeline = None;
            view.ui = UiState::default();
            view.revision = None;
            view.bytes = 0;
        }
        if view.weight() > BUDGET {
            return;
        }
        self.0.push_front(view);
        while self.0.len() > KEEP || self.0.iter().map(View::weight).sum::<usize>() > BUDGET {
            self.0.pop_back();
        }
    }

    /// Shrinks retained recent session views during minimize/idle while preserving
    /// instant switching for the most recent sessions.
    pub fn trim_for_idle(&mut self) {
        while self.0.len() > IDLE_KEEP
            || self.0.iter().map(View::weight).sum::<usize>() > IDLE_BUDGET
        {
            self.0.pop_back();
        }
        self.0.shrink_to_fit();
    }
}

impl View {
    fn weight(&self) -> usize {
        self.bytes
            + self.draft.capacity()
            + self.images.estimated_bytes()
            + self
                .session_refs
                .iter()
                .map(crate::composer_session_refs::SessionRef::estimated_bytes)
                .sum::<usize>()
    }

    fn detach(chat: &mut Chat, path: String) -> Self {
        let ui = mem::take(&mut chat.ui);
        Self {
            path,
            cwd: chat.cwd.clone(),
            messages: mem::take(&mut chat.messages),
            timeline: chat.timeline_content.take(),
            revision: chat.history_token.take(),
            bytes: chat.history_bytes,
            draft: mem::take(&mut chat.draft),
            images: mem::take(&mut chat.images),
            session_refs: mem::take(&mut chat.session_refs),
            model: chat.model.take(),
            thinking_level: mem::take(&mut chat.thinking_level),
            context_usage: chat.context_usage,
            // Do not restore transient edits, dialogs, hover or streaming state.
            ui: UiState {
                history_revision: ui.history_revision,
                timeline_revision: ui.timeline_revision,
                expanded_exchanges: ui.expanded_exchanges,
                expanded_groups: ui.expanded_groups,
                expanded_tools: ui.expanded_tools,
                expanded_files: ui.expanded_files,
                expanded_images: ui.expanded_images,
                wrapped_code: ui.wrapped_code,
                paused: ui.paused,
                last_turn_duration_ms: ui.last_turn_duration_ms,
                ..Default::default()
            },
        }
    }

    pub fn restore(self, chat: &mut Chat) {
        chat.messages = self.messages;
        chat.history_token = self.revision;
        chat.cached_open = chat.history_token.is_some();
        chat.history_bytes = self.bytes;
        chat.timeline_content = self.timeline;
        chat.ui = self.ui;
        chat.draft = self.draft;
        chat.images = self.images;
        chat.session_refs = self.session_refs;
        chat.model_choice.clone_from(&self.model);
        chat.model = self.model;
        chat.thinking_level = self.thinking_level;
        chat.context_usage = self.context_usage;
    }
}

// Estimate once on receipt, never rescan a large conversation during a switch.
// Text and tool details are also held by the rendered timeline. Images use Arc.
pub(crate) fn history_bytes(messages: &[Message]) -> usize {
    messages
        .iter()
        .map(|m| {
            let mut bytes = size_of::<Message>() + m.text.capacity() + m.thinking.capacity();
            bytes += m.command.as_ref().map_or(0, String::capacity);
            bytes += m.error_message.as_ref().map_or(0, String::capacity);
            bytes += m.details.as_ref().map_or(0, |d| d.diff.capacity());
            for s in &m.segments {
                bytes += size_of_val(s)
                    + s.text.capacity()
                    + s.summary.capacity()
                    + s.args_json.capacity()
                    + s.command_arg.as_ref().map_or(0, String::capacity);
            }
            for t in &m.tools {
                bytes += size_of_val(t) + t.summary.capacity() + t.args_json.capacity();
            }
            2 * bytes
                + m.images
                    .iter()
                    .map(|i| {
                        size_of_val(i)
                            + i.data.capacity()
                            + i.history_ref.as_ref().map_or(0, |r| r.capacity())
                    })
                    .sum::<usize>()
        })
        .sum()
}
