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
        if self.cu.poll() && self.chat.busy() {
            self.chat.cancel();
        }
        self.projects.start_if_needed(waker);
        if self.projects.poll() && self.cwd.is_empty() {
            if let Some(group) = self.projects.groups.first() {
                self.switch_to(group.cwd.clone(), None, String::new(), waker);
            }
        }
        if self.chat.poll() {
            self.projects.refresh(waker);
        }
        if let Some(Ok(branch)) = self.branch_job.as_ref().and_then(Job::poll) {
            self.branch_job = None;
            self.git_branch = branch;
        }
        if !self.chat.busy() {
            if let Some([path]) = ui.file_dialog_result("project-folder") {
                self.switch_to(
                    path.to_string_lossy().into_owned(),
                    None,
                    String::new(),
                    waker,
                );
            }
        }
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
        if self.chat.busy() {
            return;
        }
        let cwd_changed = self.cwd != cwd;
        (self.cwd, self.title, self.selected, self.renaming) = (cwd, title, session, false);
        if cwd_changed {
            self.branches_cwd.clear();
            self.diff_stat_cwd.clear();
            self.refresh_branch(waker);
        }
        self.chat
            .switch_or_connect(self.cwd.clone(), self.selected.clone(), waker.clone());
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
        if !self.cwd.is_empty() && !self.chat.busy() {
            let session = self
                .chat
                .session_file
                .clone()
                .filter(|_| self.chat.matches(&self.cwd, self.selected.as_deref()))
                .or_else(|| self.selected.clone());
            self.chat.connect(self.cwd.clone(), session, waker.clone());
        }
    }

    pub(crate) fn fresh_session(&mut self, ui: &mut Ui<'_>) {
        if self.cwd.is_empty() {
            self.choose_project(ui);
        } else {
            self.selected = None;
            self.title.clear();
            self.renaming = false;
            self.chat
                .switch_or_connect(self.cwd.clone(), None, ui.waker());
        }
    }

    pub(crate) fn render_chat_error(&mut self, ui: &mut Ui<'_>, width: f32) {
        let Some(err) = self.chat.error.clone() else {
            return;
        };
        let fatal = !self.chat.connected;
        let (d, r) = ui
            .column()
            .w(width)
            .pt(crate::skin::layout().gutter)
            .children(|ui| crate::timeline_footer::chat_error_banner(ui, &err, fatal));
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
            .unwrap_or(&self.title);
        if !title.is_empty() {
            return title.to_owned();
        }
        std::path::Path::new(&self.cwd)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&self.cwd)
            .to_owned()
    }
}
