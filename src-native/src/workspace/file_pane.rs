use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use cpui::Ui;

pub use super::file_view::is_html;
use super::{
    file_dialogs::{self, FileModal, Mutation},
    file_menu::FileAction,
    file_view::{self, HeaderEvent},
};
use crate::{
    background::Job,
    external,
    files::{self, WorkspaceEntry},
    form_controls, skin,
};

struct FilePreview {
    path: String,
    text: String,
}

#[derive(Default)]
pub struct Files {
    cwd: String,
    query: String,
    wrap: bool,
    root_entries: Option<Vec<WorkspaceEntry>>,
    children: HashMap<String, Vec<WorkspaceEntry>>,
    expanded: HashSet<String>,
    loading_dirs: HashMap<String, Job<Vec<WorkspaceEntry>>>,
    preview: Option<FilePreview>,
    pending_preview: Option<(String, Job<String>)>,
    pending_external_open: Option<String>,
    error: Option<String>,
    modal: Option<FileModal>,
}

impl Files {
    pub fn open_file(&mut self, path: String) {
        self.pending_external_open = Some(path);
    }

    pub fn view(&mut self, ui: &mut Ui<'_>, cwd: &str) -> Option<String> {
        if cwd.is_empty() {
            ui.text("先打开项目目录。").muted();
            return None;
        }
        if self.cwd != cwd {
            let pending = self.pending_external_open.take();
            *self = Self {
                cwd: cwd.into(),
                pending_external_open: pending,
                ..Self::default()
            };
            self.load_dir(ui, String::new());
        }
        if let Some(path) = self.pending_external_open.take() {
            self.load_file(ui, path);
        }
        self.poll();
        let layout = skin::layout();
        let preview_path = self
            .preview
            .as_ref()
            .map(|p| p.path.as_str())
            .or_else(|| self.pending_preview.as_ref().map(|(p, _)| p.as_str()));
        let mut open_browser = None;
        let mut action = None;
        let mut header_ev = None;

        ui.column().fill().gap(layout.small).children(|ui| {
            header_ev = file_view::header_bar(ui, cwd, preview_path);
            if let Some(error) = &self.error {
                crate::timeline_blocks::error_banner(ui, error);
            }
            if self.pending_preview.is_some()
                || (self.root_entries.is_none() && self.loading_dirs.contains_key(""))
            {
                ui.row().gap(layout.small).children(|ui| {
                    ui.spinner();
                    ui.text("正在读取…").muted();
                });
            }
            if let Some(preview) = &self.preview {
                open_browser = file_view::text_preview(
                    ui,
                    cwd,
                    &preview.path,
                    &preview.text,
                    &mut self.wrap,
                    &mut self.error,
                );
            } else if self.pending_preview.is_none()
                && let Some(root) = &self.root_entries
            {
                form_controls::search_input(ui, &mut self.query, "搜索文件或文件夹").show();
                let loading_set: HashSet<String> = self.loading_dirs.keys().cloned().collect();
                action = file_view::tree_rows(
                    ui,
                    root,
                    &self.children,
                    &self.expanded,
                    &loading_set,
                    &self.query,
                );
            }
        });

        if let Some(ev) = header_ev {
            self.handle_header(ui, ev);
        }
        if let Some(act) = action {
            if let FileAction::OpenFile(path) = &act
                && is_html(path)
            {
                open_browser = Some(path.clone());
            } else {
                self.apply_action(ui, act);
            }
        }
        if let Some(mutation) = file_dialogs::render(ui, cwd, &mut self.modal) {
            self.apply_mutation(ui, mutation);
        }
        open_browser
    }

    fn handle_header(&mut self, ui: &mut Ui<'_>, event: HeaderEvent) {
        match event {
            HeaderEvent::BackToTree => {
                self.preview = None;
                self.pending_preview = None;
                self.error = None;
            }
            HeaderEvent::NewFile => self.open_modal(
                ui,
                FileModal::Create {
                    parent: String::new(),
                    directory: false,
                    draft: String::new(),
                    error: None,
                },
            ),
            HeaderEvent::NewFolder => self.open_modal(
                ui,
                FileModal::Create {
                    parent: String::new(),
                    directory: true,
                    draft: String::new(),
                    error: None,
                },
            ),
            HeaderEvent::Refresh => self.refresh_all_open(ui),
        }
    }

    fn apply_action(&mut self, ui: &mut Ui<'_>, action: FileAction) {
        match action {
            FileAction::ToggleDir(path) => {
                if self.expanded.contains(&path) {
                    self.expanded.remove(&path);
                } else {
                    self.expanded.insert(path.clone());
                    if !self.children.contains_key(&path) && !self.loading_dirs.contains_key(&path)
                    {
                        self.load_dir(ui, path);
                    }
                }
            }
            FileAction::OpenFile(path) | FileAction::OpenSource(path) => self.load_file(ui, path),
            FileAction::OpenExternal(path) => {
                if let Err(err) = open::that(Path::new(&self.cwd).join(&path)) {
                    self.error = Some(err.to_string());
                }
            }
            FileAction::Reveal(path) => {
                let abs = Path::new(&self.cwd).join(&path);
                if let Err(err) = external::reveal_in_file_manager(&abs.to_string_lossy()) {
                    self.error = Some(err);
                }
            }
            FileAction::OpenCurrentDir => {
                if let Err(err) = open::that(Path::new(&self.cwd)) {
                    self.error = Some(err.to_string());
                }
            }
            FileAction::CopyRelative(path) => ui.copy_text(&path.replace('\\', "/")),
            FileAction::CopyAbsolute(path) => {
                let abs = Path::new(&self.cwd).join(&path);
                ui.copy_text(&abs.to_string_lossy());
            }
            FileAction::PromptCreate { parent, directory } => self.open_modal(
                ui,
                FileModal::Create {
                    parent,
                    directory,
                    draft: String::new(),
                    error: None,
                },
            ),
            FileAction::PromptRename {
                path,
                name,
                directory,
            } => self.open_modal(
                ui,
                FileModal::Rename {
                    path,
                    directory,
                    draft: name,
                    error: None,
                },
            ),
            FileAction::PromptDelete {
                path,
                name,
                directory,
            } => self.open_modal(
                ui,
                FileModal::Delete {
                    path,
                    name,
                    directory,
                    error: None,
                },
            ),
            FileAction::RefreshDir(dir) => {
                if dir.is_empty() {
                    self.refresh_all_open(ui);
                } else {
                    self.load_dir(ui, dir);
                }
            }
            FileAction::CollapseAll => self.expanded.clear(),
        }
    }

    fn apply_mutation(&mut self, ui: &Ui<'_>, mutation: Mutation) {
        match mutation {
            Mutation::Created { parent } => {
                if !parent.is_empty() {
                    self.expanded.insert(parent.clone());
                }
                self.load_dir(ui, parent);
            }
            Mutation::Changed { path, parent } => {
                let prefix = format!("{}/", path.replace('\\', "/"));
                let exact = path.replace('\\', "/");
                self.expanded
                    .retain(|k| k != &exact && !k.starts_with(&prefix));
                self.children
                    .retain(|k, _| k != &exact && !k.starts_with(&prefix));
                self.load_dir(ui, parent);
            }
        }
    }

    fn refresh_all_open(&mut self, ui: &Ui<'_>) {
        self.load_dir(ui, String::new());
        let dirs: Vec<String> = self.expanded.iter().cloned().collect();
        for dir in dirs {
            self.load_dir(ui, dir);
        }
    }

    fn open_modal(&mut self, ui: &mut Ui<'_>, modal: FileModal) {
        self.modal = Some(modal);
        ui.open_dialog(file_dialogs::DIALOG_KEY);
    }

    fn load_dir(&mut self, ui: &Ui<'_>, path: String) {
        self.error = None;
        let cwd = self.cwd.clone();
        let req = path.clone();
        let job = Job::run(ui.waker(), move || files::list_workspace_dir(&cwd, &req));
        self.loading_dirs.insert(path, job);
    }

    fn load_file(&mut self, ui: &Ui<'_>, path: String) {
        self.preview = None;
        self.error = None;
        let cwd = self.cwd.clone();
        let req = path.clone();
        let job = Job::run(ui.waker(), move || {
            files::preview_workspace_file(&cwd, &req)
        });
        self.pending_preview = Some((path, job));
    }

    fn poll(&mut self) {
        let mut finished = Vec::new();
        for (dir, job) in &self.loading_dirs {
            if let Some(res) = job.poll() {
                finished.push((dir.clone(), res));
            }
        }
        for (dir, res) in finished {
            self.loading_dirs.remove(&dir);
            match res {
                Ok(entries) => {
                    if dir.is_empty() {
                        self.root_entries = Some(entries);
                    } else {
                        self.children.insert(dir, entries);
                    }
                }
                Err(err) => self.error = Some(err),
            }
        }
        if let Some((path, job)) = &self.pending_preview
            && let Some(res) = job.poll()
        {
            let path = path.clone();
            self.pending_preview = None;
            match res {
                Ok(text) => self.preview = Some(FilePreview { path, text }),
                Err(err) => self.error = Some(err),
            }
        }
    }
}
