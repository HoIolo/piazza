use cpui::{FileDialog, Ui, Waker};

use crate::{app::Piazza, background::Job, external, git};

impl Piazza {
    pub(crate) fn new() -> Self {
        let apps = external::list_apps();
        let preferred = apps.iter().position(|a| !a.path.is_empty()).unwrap_or(0);
        Self {
            project_trust: crate::config::project_trust_level().unwrap_or_default(),
            terminal_height: 260.0,
            external_apps: apps,
            preferred_app: preferred,
            panel: crate::workspace::Panel::new(),
            ..Self::default()
        }
    }

    pub(crate) fn poll_background(&mut self, ui: &mut Ui<'_>, waker: &Waker) {
        self.cu.ensure_started(waker);
        if self.cu.poll() {
            if self.chat.busy() {
                self.chat.cancel();
            }
            self.bg_chats.cancel_all_busy();
            self.panel.cancel_all_busy();
        }
        self.projects.start_if_needed(waker);
        if self.projects.poll() {
            self.sidebar.order.invalidate_sessions();
            if self.sidebar.order.remember_projects(&self.projects.groups)
                && let Err(error) = self.sidebar.order.save()
            {
                self.projects.error = Some(format!("保存侧栏排序失败：{error}"));
            }
            let startup = self.projects.startup.take();
            if self.cwd.is_empty()
                && let Some(group) = self.projects.groups.first()
            {
                let cwd = group.cwd.clone();
                if let Some(worker) = startup.and_then(|boot| boot.take(&cwd)) {
                    self.cwd = cwd.clone();
                    self.refresh_branch(waker);
                    self.chat.use_initial_worker(cwd, worker, waker.clone());
                } else {
                    self.switch_to(cwd, None, String::new(), waker);
                }
            }
            self.projects.ensure_session_visible(
                self.chat.session_file.as_deref(),
                self.chat.session_persisted,
                waker,
            );
            self.bg_chats
                .ensure_sessions_visible(&mut self.projects, waker);
        }
        let refresh_fg = self.chat.poll();
        if let Some(path) = self.chat.session_file.clone()
            && self.chat.session_persisted
            && self.selected.as_deref() != Some(path.as_str())
        {
            if let Some(prev) = self.selected.as_deref()
                && !crate::chat::same_path(prev, &path)
            {
                self.panel
                    .switch_session(&self.cwd, Some(prev), &self.cwd, Some(&path));
            }
            self.selected = Some(path);
        }
        let refresh_bg = self.bg_chats.poll();
        self.panel.poll_all();
        if refresh_fg || refresh_bg {
            self.projects.refresh(waker);
        }
        if let Some(Ok(branch)) = self.branch_job.as_ref().and_then(Job::poll) {
            self.branch_job = None;
            self.git_branch = branch;
        }
        if let Some([path]) = ui.file_dialog_result("project-folder") {
            self.switch_to(
                path.to_string_lossy().into_owned(),
                None,
                String::new(),
                waker,
            );
        }
        self.updater.poll(ui);
        let boot_ready = !self.projects.groups.is_empty()
            || self.chat.connected
            || self.chat.sleeping
            || self.chat.error.is_some();
        self.updater.maybe_auto_check(waker, boot_ready);
    }

    pub(crate) fn choose_project(&mut self, ui: &mut Ui<'_>) {
        ui.show_file_dialog(
            "project-folder",
            FileDialog::open_folder().title("打开项目目录"),
        );
    }

    pub(crate) fn switch_to(
        &mut self,
        cwd: String,
        session: Option<String>,
        title: String,
        waker: &Waker,
    ) {
        if session.is_some() && self.chat.matches(&cwd, session.as_deref()) {
            self.renaming = false;
            if !title.is_empty() {
                self.title = title;
            }
            return;
        }
        let prev_cwd = self.cwd.clone();
        let outgoing_session = if self.chat.session_persisted
            || self.selected.is_some()
            || self.chat.has_pending_work()
        {
            self.chat
                .session_path()
                .or(self.selected.as_deref())
                .map(str::to_owned)
        } else {
            None
        };
        let cwd_changed = !crate::chat::same_path(&self.cwd, &cwd);
        self.panel.switch_session(
            &prev_cwd,
            outgoing_session.as_deref(),
            &cwd,
            session.as_deref(),
        );
        self.chat.remember_position();
        let positions = std::mem::take(&mut self.chat.history_positions);
        let live = self.bg_chats.take_matching(&cwd, session.as_deref());
        let cached = self.bg_chats.views.take(&cwd, session.as_deref());
        if self.chat.has_pending_work() {
            self.bg_chats.push(std::mem::take(&mut self.chat));
        } else {
            self.bg_chats.views.save(&mut self.chat);
        }
        (self.cwd, self.title, self.selected, self.renaming) = (cwd, title, session, false);
        if cwd_changed {
            self.branches_cwd.clear();
            self.diff_stat_cwd.clear();
            self.refresh_branch(waker);
        }
        if let Some(mut bg) = live {
            self.chat.retire_worker();
            bg.history_positions = positions;
            bg.restore_position();
            self.chat = bg;
        } else {
            self.chat.history_positions = positions;
            self.chat.switch_or_connect(
                self.cwd.clone(),
                self.selected.clone(),
                waker.clone(),
                cached,
            );
        }
        if self.chat.swarm.view.is_none() {
            self.panel.close_swarm();
        }
    }

    pub(crate) fn refresh_branch(&mut self, waker: &Waker) {
        let cwd = self.cwd.clone();
        self.git_branch = None;
        if !cwd.is_empty() {
            self.branch_job = Some(Job::run(waker.clone(), move || {
                Ok(git::current_branch(&cwd))
            }));
        }
    }

    pub(crate) fn reconnect(&mut self, waker: &Waker) {
        if !self.cwd.is_empty() && !self.chat.has_pending_work() {
            let session = self
                .chat
                .session_file
                .clone()
                .or_else(|| self.selected.clone());
            self.chat.connect(self.cwd.clone(), session, waker.clone());
        }
    }

    pub(crate) fn fresh_session(&mut self, ui: &mut Ui<'_>) {
        if self.cwd.is_empty() {
            self.choose_project(ui);
        } else {
            self.switch_to(self.cwd.clone(), None, String::new(), &ui.waker());
        }
    }

    pub(crate) fn discard_and_fresh_session(&mut self, ui: &mut Ui<'_>) {
        self.chat = crate::chat::Chat::default();
        self.panel.discard_current();
        self.selected = None;
        self.title.clear();
        self.renaming = false;
        if !self.cwd.is_empty() {
            self.chat.connect(self.cwd.clone(), None, ui.waker());
        }
    }

    pub(crate) fn render_chat_error(&mut self, ui: &mut Ui<'_>, width: f32) {
        let Some(err) = self.chat.error.clone() else {
            return;
        };
        let fatal = !self.chat.connected && !self.chat.sleeping;
        let (d, r) = ui
            .column()
            .w(width)
            .pt(crate::skin::layout().gutter)
            .children(|ui| {
                crate::timeline_footer::chat_error_banner(ui, &mut self.chat.ui, &err, fatal)
            });
        if d {
            self.chat.error = None;
        } else if r {
            self.reconnect(&ui.waker());
        }
    }

    pub(crate) fn apply_composer(&mut self, ui: &mut Ui<'_>, outcome: crate::composer::Outcome) {
        if let Some(lvl) = outcome.trust
            && self.project_trust != lvl
        {
            self.project_trust = lvl.into();
            self.reconnect(&ui.waker());
        }
        if outcome.new_session {
            self.fresh_session(ui);
        }
    }

    pub(crate) fn session_title(&self) -> String {
        let title = self
            .chat
            .session_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .or_else(|| (!self.title.is_empty()).then_some(self.title.as_str()))
            .or_else(|| {
                self.projects
                    .session_title(self.chat.session_file.as_deref())
            });
        if let Some(title) = title {
            return title.to_owned();
        }
        std::path::Path::new(&self.cwd)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&self.cwd)
            .to_owned()
    }
}
