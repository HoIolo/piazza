use crate::{
    chat::{Chat, same_path},
    chat_ui::types::MessageImage,
};

/// A click on the cached composer is valid only for this exact session and input.
/// The draft and attachments remain editable until the worker acknowledges both
/// state and history. No prompt is sent to a worker still switching sessions.
pub(crate) struct PendingSend {
    path: String,
    revision: String,
    model: (String, String),
    text: String,
    images: Vec<MessageImage>,
}

impl PendingSend {
    fn matches(&self, chat: &Chat) -> bool {
        chat.session_file
            .as_deref()
            .is_some_and(|p| same_path(p, &self.path))
            && chat.history_token.as_ref() == Some(&self.revision)
            && chat
                .model
                .as_ref()
                .is_some_and(|m| m.provider == self.model.0 && m.id == self.model.1)
            && !chat.images.loading()
            && self.text == chat.draft
            && self.images == chat.images.message_images()
            && !chat.has_pending_work()
    }
}

impl Chat {
    pub(crate) fn composer_ready(&self) -> bool {
        self.pending_send.is_none()
            && self.model.is_some()
            && !self.images.loading()
            && ((self.connected && !self.loading_history)
                || (self.cached_open
                    && self.history_token.is_some()
                    && self.has_worker()
                    && !self.has_pending_work()))
    }

    pub(crate) fn stage_send(&mut self) {
        if !self.composer_ready() || (self.draft.trim().is_empty() && !self.images.has_images()) {
            return;
        }
        if let (Some(path), Some(revision), Some(model)) =
            (&self.session, &self.history_token, &self.model)
        {
            self.pending_send = Some(PendingSend {
                path: path.clone(),
                revision: revision.clone(),
                model: (model.provider.clone(), model.id.clone()),
                text: self.draft.clone(),
                images: self.images.message_images(),
            });
        }
    }

    pub(crate) fn finish_cached_open(&mut self) {
        if !self.cached_open || !self.connected || self.loading_history || self.switching.is_some()
        {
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
