use std::path::Path;

use cpui::{IconName, Ui};

use super::file_view;
pub use super::file_view::is_html;
use crate::{
    background::Job,
    files::{self, WorkspaceEntry},
    skin,
};

enum Content {
    Directory(Vec<WorkspaceEntry>),
    Text(String),
}
#[derive(Default)]
pub struct Files {
    cwd: String,
    path: String,
    query: String,
    pending: Option<Job<Content>>,
    content: Option<Content>,
    error: Option<String>,
}

impl Files {
    pub fn view(&mut self, ui: &mut Ui<'_>, cwd: &str) -> Option<String> {
        if cwd.is_empty() {
            ui.text("先打开项目目录。").muted();
            return None;
        }
        if self.cwd != cwd {
            *self = Self {
                cwd: cwd.into(),
                ..Self::default()
            };
            self.load(ui, String::new(), true);
        }
        self.poll();
        let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
        let mut open_browser = None;
        ui.column().fill().gap(layout.small).children(|ui| {
            ui.row().w_fill().h(30.0).gap(layout.tiny).children(|ui| {
                if !self.path.is_empty()
                    && ui
                        .button("返回上一级")
                        .icon(IconName::ArrowLeft)
                        .icon_only()
                        .small()
                        .ghost()
                        .clicked()
                {
                    let parent = Path::new(&self.path).parent().unwrap_or(Path::new(""));
                    self.load(ui, parent.to_string_lossy().into_owned(), true);
                }
                let crumb = if self.path.is_empty() {
                    "项目根目录".to_owned()
                } else {
                    self.path.replace('\\', "/")
                };
                ui.text(crumb)
                    .text_size(12.5)
                    .text_color(colors.secondary)
                    .truncate()
                    .w_fill();
            });
            if let Some(error) = &self.error {
                crate::timeline_blocks::error_banner(ui, error);
            }
            if self.pending.is_some() {
                ui.row().gap(layout.small).children(|ui| {
                    ui.spinner();
                    ui.text("正在读取…").muted();
                });
            }
            match &self.content {
                Some(Content::Directory(entries)) => {
                    ui.text_input(&mut self.query)
                        .placeholder("搜索当前目录")
                        .small()
                        .w_fill();
                    if let Some((path, directory)) =
                        file_view::directory_rows(ui, entries, &self.query)
                    {
                        self.load(ui, path, directory);
                    }
                }
                Some(Content::Text(text)) => {
                    open_browser =
                        file_view::text_preview(ui, cwd, &self.path, text, &mut self.error);
                }
                None => {}
            }
        });
        open_browser
    }

    fn load(&mut self, ui: &Ui<'_>, path: String, directory: bool) {
        (self.path, self.error, self.content) = (path.clone(), None, None);
        let cwd = self.cwd.clone();
        self.pending = Some(Job::run(ui.waker(), move || {
            if directory {
                files::list_workspace_dir(&cwd, &path).map(Content::Directory)
            } else {
                files::preview_workspace_file(&cwd, &path).map(Content::Text)
            }
        }));
    }

    fn poll(&mut self) {
        if let Some(result) = self.pending.as_ref().and_then(Job::poll) {
            self.pending = None;
            match result {
                Ok(content) => self.content = Some(content),
                Err(error) => self.error = Some(error),
            }
        }
    }
}
