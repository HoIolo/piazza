use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use cpui::{Bitmap, Ui};

pub use super::file_icons::is_html;
use super::{
    file_dialogs::{self, FileModal, Mutation},
    file_icons::{is_audio, is_raster_image, is_video},
    file_menu::FileAction,
    file_view::{self, HeaderEvent},
    media_preview::MediaPlayer,
};
use crate::{
    background::Job,
    external,
    files::{self, WorkspaceEntry},
    form_controls, skin,
};

const MAX_INLINE_IMAGE_BYTES: u64 = 32 * 1024 * 1024;

enum FilePreview {
    Text {
        path: String,
        text: String,
    },
    Video {
        path: String,
        abs: PathBuf,
        size: u64,
    },
    Audio {
        path: String,
        abs: PathBuf,
        size: u64,
    },
    Image {
        path: String,
        abs: PathBuf,
        size: u64,
        bitmap: Bitmap,
        raw_bytes: Vec<u8>,
    },
    Unsupported {
        path: String,
        abs: PathBuf,
        size: Option<u64>,
        reason: String,
    },
}

impl FilePreview {
    fn path(&self) -> &str {
        match self {
            Self::Text { path, .. }
            | Self::Video { path, .. }
            | Self::Audio { path, .. }
            | Self::Image { path, .. }
            | Self::Unsupported { path, .. } => path.as_str(),
        }
    }
}

enum LoadedFile {
    Text(String),
    Image {
        abs: PathBuf,
        size: u64,
        bitmap: Bitmap,
        raw_bytes: Vec<u8>,
    },
    Unsupported {
        abs: PathBuf,
        size: Option<u64>,
        reason: String,
    },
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
    pending_preview: Option<(String, Job<LoadedFile>)>,
    pending_external_open: Option<String>,
    media: MediaPlayer,
    error: Option<String>,
    modal: Option<FileModal>,
}

impl Files {
    pub fn open_file(&mut self, path: String) {
        self.pending_external_open = Some(path);
    }

    pub fn hide(&mut self) {
        self.media.pause_and_hide();
    }

    pub fn stop_media(&mut self) {
        self.media.stop();
    }

    pub fn is_video_preview(&self) -> bool {
        matches!(self.preview, Some(FilePreview::Video { .. }))
            || self.pending_external_open.as_deref().is_some_and(is_video)
    }

    #[cfg(test)]
    pub fn media_bounds(&self) -> Option<cpui::Rect> {
        self.media.last_bounds()
    }

    pub fn view(&mut self, ui: &mut Ui<'_>, cwd: &str, covered: bool) -> Option<String> {
        if cwd.is_empty() {
            self.media.stop();
            ui.text("先打开项目目录。").muted();
            return None;
        }
        if self.cwd != cwd {
            self.media.stop();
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
            .map(FilePreview::path)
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
            match &self.preview {
                Some(FilePreview::Text { path, text }) => {
                    self.media.hide();
                    open_browser = file_view::text_preview(
                        ui,
                        cwd,
                        path,
                        text,
                        &mut self.wrap,
                        &mut self.error,
                    );
                }
                Some(FilePreview::Video { path, abs, size }) => {
                    file_view::media_preview_bar(ui, abs, path, *size, true, &mut self.error);
                    self.media.view(ui, abs, true, covered);
                }
                Some(FilePreview::Audio { path, abs, size }) => {
                    file_view::media_preview_bar(ui, abs, path, *size, false, &mut self.error);
                    self.media.view(ui, abs, false, covered);
                }
                Some(FilePreview::Image {
                    path,
                    abs,
                    size,
                    bitmap,
                    raw_bytes,
                }) => {
                    self.media.hide();
                    file_view::image_preview(
                        ui,
                        abs,
                        path,
                        *size,
                        bitmap,
                        raw_bytes,
                        &mut self.error,
                    );
                }
                Some(FilePreview::Unsupported {
                    path,
                    abs,
                    size,
                    reason,
                }) => {
                    self.media.hide();
                    file_view::unsupported_preview(ui, abs, path, *size, reason, &mut self.error);
                }
                None => {
                    self.media.hide();
                    if self.pending_preview.is_none()
                        && let Some(root) = &self.root_entries
                    {
                        form_controls::search_input(ui, &mut self.query, "搜索文件或文件夹").show();
                        let loading_set: HashSet<String> =
                            self.loading_dirs.keys().cloned().collect();
                        action = file_view::tree_rows(
                            ui,
                            root,
                            &self.children,
                            &self.expanded,
                            &loading_set,
                            &self.query,
                        );
                    }
                }
            }
        });

        if let Some(ev) = header_ev {
            self.handle_header(ui, ev);
        }
        if let Some(act) = action {
            if let FileAction::OpenFile(path) = &act
                && is_html(path)
            {
                self.media.stop();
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
                self.media.stop();
                self.preview = None;
                self.pending_preview = None;
                self.error = None;
            }
            HeaderEvent::OpenInFileManager => {
                if let Err(err) = external::open_default(Path::new(&self.cwd)) {
                    self.error = Some(err);
                }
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
            FileAction::OpenFile(path) => self.load_file(ui, path),
            FileAction::OpenSource(path) => self.load_text_source(ui, path),
            FileAction::OpenExternal(path) => {
                let abs = Path::new(&self.cwd).join(&path);
                if let Err(err) = external::open_default(&abs) {
                    self.error = Some(err);
                }
            }
            FileAction::Reveal(path) => {
                let abs = Path::new(&self.cwd).join(&path);
                if let Err(err) = external::reveal_in_file_manager(&abs.to_string_lossy()) {
                    self.error = Some(err);
                }
            }
            FileAction::OpenCurrentDir => {
                if let Err(err) = external::open_default(Path::new(&self.cwd)) {
                    self.error = Some(err);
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
        self.media.stop();
        self.preview = None;
        self.pending_preview = None;
        self.error = None;
        let resolved = match files::workspace_path(&self.cwd, &path) {
            Ok(abs) => abs,
            Err(err) => {
                self.error = Some(err);
                return;
            }
        };
        if !resolved.is_file() {
            self.error = Some("只能预览普通文件".into());
            return;
        }
        let size = std::fs::metadata(&resolved).map(|m| m.len()).ok();
        if is_video(&path) {
            self.preview = Some(FilePreview::Video {
                path,
                abs: resolved,
                size: size.unwrap_or(0),
            });
            return;
        }
        if is_audio(&path) {
            self.preview = Some(FilePreview::Audio {
                path,
                abs: resolved,
                size: size.unwrap_or(0),
            });
            return;
        }
        let cwd = self.cwd.clone();
        let req = path.clone();
        let abs = resolved.clone();
        let job = Job::run(ui.waker(), move || {
            if is_raster_image(&req) {
                return Ok(load_image_or_fallback(abs, size));
            }
            match files::preview_workspace_file(&cwd, &req) {
                Ok(text) => Ok(LoadedFile::Text(text)),
                Err(reason) => Ok(LoadedFile::Unsupported { abs, size, reason }),
            }
        });
        self.pending_preview = Some((path, job));
    }

    fn load_text_source(&mut self, ui: &Ui<'_>, path: String) {
        self.media.stop();
        self.preview = None;
        self.pending_preview = None;
        self.error = None;
        let resolved = match files::workspace_path(&self.cwd, &path) {
            Ok(abs) => abs,
            Err(err) => {
                self.error = Some(err);
                return;
            }
        };
        let size = std::fs::metadata(&resolved).map(|m| m.len()).ok();
        let cwd = self.cwd.clone();
        let req = path.clone();
        let job = Job::run(ui.waker(), move || {
            match files::preview_workspace_file(&cwd, &req) {
                Ok(text) => Ok(LoadedFile::Text(text)),
                Err(reason) => Ok(LoadedFile::Unsupported {
                    abs: resolved,
                    size,
                    reason,
                }),
            }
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
                Ok(LoadedFile::Text(text)) => {
                    self.preview = Some(FilePreview::Text { path, text });
                }
                Ok(LoadedFile::Image {
                    abs,
                    size,
                    bitmap,
                    raw_bytes,
                }) => {
                    self.preview = Some(FilePreview::Image {
                        path,
                        abs,
                        size,
                        bitmap,
                        raw_bytes,
                    });
                }
                Ok(LoadedFile::Unsupported { abs, size, reason }) => {
                    self.preview = Some(FilePreview::Unsupported {
                        path,
                        abs,
                        size,
                        reason,
                    });
                }
                Err(err) => self.error = Some(err),
            }
        }
    }
}

fn load_image_or_fallback(abs: PathBuf, size: Option<u64>) -> LoadedFile {
    let sz = size.unwrap_or(0);
    if sz == 0 || sz > MAX_INLINE_IMAGE_BYTES {
        return LoadedFile::Unsupported {
            abs,
            size,
            reason: "图片过大或为空，请使用系统应用打开".into(),
        };
    }
    let Ok(raw_bytes) = std::fs::read(&abs) else {
        return LoadedFile::Unsupported {
            abs,
            size,
            reason: "无法读取图片文件".into(),
        };
    };
    let decoded = if raw_bytes.starts_with(&[0xff, 0xd8]) {
        Bitmap::from_jpeg(&raw_bytes).ok()
    } else if raw_bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Bitmap::from_png(&raw_bytes).ok()
    } else {
        Bitmap::from_png(&raw_bytes)
            .or_else(|_| Bitmap::from_jpeg(&raw_bytes))
            .ok()
    };
    match decoded {
        Some(bitmap) => LoadedFile::Image {
            abs,
            size: sz,
            bitmap,
            raw_bytes,
        },
        None => LoadedFile::Unsupported {
            abs,
            size,
            reason: "暂不支持内置解码此图片，请使用系统应用打开".into(),
        },
    }
}
