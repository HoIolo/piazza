use std::mem;

use cpui::Waker;

use crate::{
    chat::{Chat, same_path},
    chat_sync::Switch,
    context_window,
    protocol::command,
    session_views::View,
    worker::Worker,
};

impl Chat {
    pub(crate) fn remember_position(&mut self) {
        if !self.ephemeral
            && let Some(path) = self.session_file.as_ref().or(self.session.as_ref())
        {
            if let Some(pos) = self.ui.history.reading_position() {
                self.history_positions.insert(path.clone(), pos);
            } else {
                self.history_positions.remove(path);
            }
        }
    }

    pub(crate) fn restore_position(&mut self) {
        let pos = self
            .session_path()
            .and_then(|p| self.history_positions.get(p))
            .copied();
        self.ui.history = Default::default();
        self.ui.history.restore(pos);
    }

    pub fn connect(&mut self, cwd: String, session: Option<String>, waker: Waker) {
        self.remember_position();
        let draft = self.matches(&cwd, session.as_deref()).then(|| {
            (
                mem::take(&mut self.draft),
                mem::take(&mut self.images),
                mem::take(&mut self.session_refs),
            )
        });
        self.prepare(cwd, session, None, false);
        if let Some((text, images, session_refs)) = draft {
            self.draft = text;
            self.images = images;
            self.session_refs = session_refs;
        }
        self.start_worker(waker);
    }

    pub(crate) fn switch_or_connect(
        &mut self,
        cwd: String,
        session: Option<String>,
        waker: Waker,
        view: Option<View>,
    ) {
        // Never have two outstanding switches on the same RPC channel.
        let reuse = (self.connected || self.loading_history)
            && self.has_worker()
            && !self.ephemeral
            && same_path(&self.cwd, &cwd)
            && !self.has_pending_work();
        let wait = match self.switching {
            Some(Switch::AfterHistory) => Some(Switch::AfterHistory),
            Some(_) => Some(Switch::AfterSwitch),
            None if self.loading_history => Some(Switch::AfterHistory),
            None => None,
        };
        self.prepare(cwd, session, view, reuse);
        self.waker = Some(waker.clone());
        self.start_preview(waker.clone());
        if !reuse {
            self.start_worker(waker);
        } else if wait.is_some() {
            self.switching = wait;
            self.loading_history = true;
        } else {
            self.request_switch();
        }
    }

    fn prepare(&mut self, cwd: String, session: Option<String>, view: Option<View>, reuse: bool) {
        let mut next = Self {
            history_positions: mem::take(&mut self.history_positions),
            session_persisted: session.is_some(),
            ephemeral: self.ephemeral,
            cwd,
            session,
            ..Self::default()
        };
        if reuse {
            next.worker = self.worker.take();
            next.context_windows = mem::take(&mut self.context_windows);
            next.commands = mem::take(&mut self.commands);
            next.models = mem::take(&mut self.models);
        } else {
            self.retire_worker();
            next.context_windows = context_window::read_saved_windows();
        }
        if let Some(view) = view {
            view.restore(&mut next);
        }
        next.restore_position();
        *self = next;
    }

    fn start_worker(&mut self, waker: Waker) {
        self.waker = Some(waker.clone());
        self.retire_worker();
        match Worker::start(
            self.cwd.clone(),
            self.session.clone(),
            self.ephemeral,
            waker,
        ) {
            Ok(worker) => self.attach_worker(worker),
            Err(error) => self.closed(error),
        }
    }

    pub(crate) fn use_initial_worker(&mut self, cwd: String, worker: Worker, waker: Waker) {
        if std::env::var_os("CPUI_TRACE").is_some() {
            eprintln!("piazza: prewarm-attached");
        }
        self.prepare(cwd, None, None, false);
        self.waker = Some(waker);
        self.attach_worker(worker);
    }

    pub(crate) fn attach_worker(&mut self, worker: Worker) {
        self.sleeping = false;
        self.worker = Some(worker);
        self.touch_activity();
        self.send(command("get_state"));
        self.load_history();
        self.send(command("get_available_models"));
        self.send(command("get_available_thinking_levels"));
        self.send(command("get_commands"));
        self.send(command("get_session_stats"));
        self.request_swarm_view();
    }

    pub(crate) fn retire_worker(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.retire();
        }
    }

    // A fork replaces the active branch. Its source must never be cached under
    // the destination path while Pi is still sending the new history.
    pub(crate) fn reload_fork(&mut self) {
        self.preview = Default::default();
        self.remember_position();
        self.connected = false;
        self.session = None;
        self.session_file = None;
        self.history_token = None;
        self.history_bytes = 0;
        self.messages.clear();
        self.timeline_content = None;
        self.ui = Default::default();
        self.swarm.clear();
        self.refreshing_projects = true;
        self.send(command("get_state"));
        self.send(command("get_session_stats"));
        self.load_history();
    }
}
