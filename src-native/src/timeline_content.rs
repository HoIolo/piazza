use std::collections::HashMap;

#[cfg(test)]
#[path = "timeline_content_tests.rs"]
mod tests;

use crate::{
    chat::Chat,
    chat_ui::{
        exchange::{self, Exchange},
        exchange_tools::restore_tools,
        types::ToolExec,
    },
};

// Updated by stream events, never by a layout pass. Counts also cover local optimistic
// prompt/steer actions before the worker has replied.
#[derive(Default, PartialEq)]
struct LiveKey {
    revision: u64,
    prompt: bool,
    rounds: usize,
    steers: usize,
    stream: usize,
    thought: usize,
    segments: usize,
    thinking: bool,
    tool: bool,
}

impl LiveKey {
    fn read(chat: &Chat) -> Self {
        Self {
            revision: chat.ui.timeline_revision,
            prompt: chat.prompt.is_some(),
            rounds: chat.ui.live_rounds.len(),
            steers: chat.ui.pending_steers.len(),
            stream: chat.stream.len(),
            thought: chat.thinking_stream.len(),
            segments: chat.ui.live_segments.len(),
            thinking: chat.busy() && chat.ui.live_thinking_active,
            tool: chat.tool.is_some(),
        }
    }
}

pub(crate) struct TimelineContent {
    message_count: usize,
    history_len: usize,
    users: usize,
    last_user: usize,
    key: LiveKey,
    pub(super) exchanges: Vec<Exchange>,
    pub(super) tools: HashMap<String, ToolExec>,
}

impl TimelineContent {
    fn new(chat: &Chat) -> Self {
        let exchanges = exchange::history(&chat.messages);
        Self {
            message_count: chat.messages.len(),
            history_len: exchanges.len(),
            users: exchanges.iter().filter(|e| e.user.is_some()).count(),
            last_user: chat
                .messages
                .iter()
                .rposition(|m| m.role == "user" && !m.steered)
                .unwrap_or(0),
            key: LiveKey::default(),
            exchanges,
            tools: restore_tools(&chat.messages, &HashMap::new()),
        }
    }

    pub(super) fn sync(chat: &mut Chat) {
        let mut cache = chat
            .timeline_content
            .take()
            .filter(|c| c.message_count == chat.messages.len())
            .unwrap_or_else(|| Self::new(chat));
        let key = LiveKey::read(chat);
        if key != cache.key {
            // A submitted prompt starts a new exchange. A resume or a steer may
            // continue the last saved one, so rebuild it from its original boundary.
            if key.prompt && !cache.key.prompt && cache.key != LiveKey::default() {
                cache.restore_last(chat);
            }
            let continuation = !key.prompt;
            let keep = cache.history_len.saturating_sub(usize::from(continuation));
            cache.exchanges.truncate(keep);
            let start = if continuation {
                cache.last_user
            } else {
                cache.message_count
            };
            let ordinal = cache.users.saturating_sub(usize::from(continuation));
            cache
                .exchanges
                .extend(exchange::group_from(chat, start, ordinal));
            cache.key = key;
        }
        chat.timeline_content = Some(cache);
    }

    fn restore_last(&mut self, chat: &Chat) {
        self.exchanges.truncate(self.history_len.saturating_sub(1));
        if let Some(mut ex) = exchange::history(&chat.messages[self.last_user..]).pop() {
            ex.user_index = self.users.checked_sub(1);
            self.exchanges.push(ex);
        }
    }
}
