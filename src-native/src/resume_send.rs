use crate::{
    chat::{Chat, same_path},
    chat_ui::types::MessageImage,
};

/// A click on the cached or sleeping composer is valid only for this exact session
/// and input. The draft and attachments remain editable until the worker acknowledges
/// both state and history. No prompt is sent to a worker still switching sessions.
pub(crate) struct PendingSend {
    path: Option<String>,
    revision: Option<String>,
    model: (String, String),
    text: String,
    images: Vec<MessageImage>,
    session_refs: Vec<crate::composer_session_refs::SessionRef>,
}

impl PendingSend {
    fn matches(&self, chat: &Chat) -> bool {
        let session_matches = match (&self.path, &self.revision) {
            (Some(path), Some(revision)) => {
                chat.session_file
                    .as_deref()
                    .is_some_and(|p| same_path(p, path))
                    && chat.history_token.as_ref() == Some(revision)
            }
            (None, None) => chat.messages.is_empty(),
            _ => false,
        };
        session_matches
            && chat
                .model
                .as_ref()
                .is_some_and(|m| m.provider == self.model.0 && m.id == self.model.1)
            && !chat.images.loading()
            && self.text == chat.draft
            && self.images == chat.images.message_images()
            && self.session_refs == chat.session_refs
            && !chat.has_pending_work()
    }
}

impl Chat {
    pub(crate) fn composer_ready(&self) -> bool {
        self.pending_send.is_none()
            && self.model.is_some()
            && !self.images.loading()
            && ((self.connected && !self.loading_history)
                || (self.sleeping && !self.has_pending_work())
                || (self.cached_open
                    && self.has_worker()
                    && !self.has_pending_work()
                    && (self.history_token.is_some()
                        || (self.session.is_none() && self.messages.is_empty()))))
    }

    pub(crate) fn stage_send(&mut self) {
        if !self.composer_ready() || (self.draft.trim().is_empty() && !self.images.has_images()) {
            return;
        }
        let Some(model) = self.model.as_ref() else {
            return;
        };
        let persisted = self
            .session_path()
            .zip(self.history_token.as_deref())
            .filter(|_| self.session_persisted || self.session.is_some());
        let (path, revision) = if let Some((path, revision)) = persisted {
            (Some(path.to_owned()), Some(revision.to_owned()))
        } else if self.sleeping && self.messages.is_empty() {
            (None, None)
        } else {
            return;
        };
        self.pending_send = Some(PendingSend {
            path,
            revision,
            model: (model.provider.clone(), model.id.clone()),
            text: self.draft.clone(),
            images: self.images.message_images(),
            session_refs: self.session_refs.clone(),
        });
    }

    pub(crate) fn finish_cached_open(&mut self) {
        if !self.connected || self.loading_history || self.switching.is_some() {
            return;
        }
        self.waking_from_sleep = false;
        self.flush_wake_commands();
        if !self.cached_open {
            return;
        }
        self.cached_open = false;
        if let Some(pending) = self.pending_send.take() {
            if pending.matches(self) {
                self.submit();
            } else {
                self.ui.send_flight.disarm();
                self.error = Some("会话、模型或草稿有变化，消息未发送。请确认后重试。".into());
            }
        }
    }
}

#[cfg(test)]
#[path = "resume_send_tests.rs"]
mod tests;
