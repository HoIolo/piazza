mod project;
mod tail;
#[cfg(test)]
mod tests;

use crate::{background::Job, chat::Chat, protocol::Message};
use cpui::Waker;

/// A disposable, read-only timeline. It never owns a model, history token,
/// command channel or draft. Switching to a different Chat drops its receiver.
#[derive(Default)]
pub(crate) struct Preview {
    job: Option<Job<Option<Vec<Message>>>>,
    pub(crate) view: Option<Box<Chat>>,
}

impl Chat {
    pub(crate) fn start_preview(&mut self, waker: Waker) {
        let Some(path) = self.session.clone() else {
            return;
        };
        if self.ephemeral
            || !self.messages.is_empty()
            || self.history_token.is_some()
            || self.ui.history.reading_position().is_some()
        {
            return;
        }
        let cwd = self.cwd.clone();
        self.preview.job = Some(Job::run(waker, move || Ok(tail::read(&path, &cwd))));
    }

    pub(crate) fn poll_preview(&mut self) {
        let Some(result) = self.preview.job.as_ref().and_then(Job::poll) else {
            return;
        };
        self.preview.job = None;
        let Ok(Some(messages)) = result else {
            return;
        };
        if !self.loading_history || !self.messages.is_empty() || !self.has_worker() {
            return;
        }
        let mut view = Box::new(Chat {
            cwd: self.cwd.clone(),
            session: self.session.clone(),
            ephemeral: true,
            loading_history: true,
            messages,
            ..Default::default()
        });
        view.ui.paused = crate::chat_ui::exchange_tools::was_paused(&view.messages);
        if std::env::var_os("CPUI_TRACE").is_some() {
            eprintln!("piazza: preview {}", view.messages.len());
        }
        self.preview.view = Some(view);
    }

    pub(crate) fn finish_preview(&mut self) {
        if let Some(view) = std::mem::take(&mut self.preview).view {
            if std::env::var_os("CPUI_TRACE").is_some() {
                eprintln!("piazza: history-ready");
            }
            self.ui.history.adopt_preview(&view.ui.history);
        }
    }
}
