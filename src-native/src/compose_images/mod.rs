#[cfg(test)]
mod tests;
mod tray;

use std::path::PathBuf;

use base64::Engine;
use cpui::{Bitmap, FileDialog, Shortcut, Ui};
use serde_json::{Value, json};
use tray::{ComposerImage, is_image_path, render_tray};

use crate::{
    attachments,
    background::Job,
    clipboard_image::{self, ClipboardPayload},
    skin,
};

const LIMIT: usize = 8;

#[derive(Default)]
pub struct Images {
    files: Vec<ComposerImage>,
    loading: Option<Job<Vec<ComposerImage>>>,
    error: Option<String>,
}

impl Images {
    pub fn has_images(&self) -> bool {
        !self.files.is_empty()
    }
    pub fn loading(&self) -> bool {
        self.loading.is_some()
    }
    pub fn clear(&mut self) {
        self.files.clear();
        self.error = None;
    }
    pub fn can_add(&self, busy: bool) -> bool {
        !busy && !self.loading() && self.files.len() < LIMIT
    }

    pub fn open_picker(&self, ui: &mut Ui<'_>, key: impl std::hash::Hash + Copy) {
        ui.show_file_dialog(
            key,
            FileDialog::open_files().filter("图片", &["png", "jpg", "jpeg", "gif", "webp"]),
        );
    }

    pub fn content(&self) -> Vec<Value> {
        self.files
            .iter()
            .map(|i| json!({ "type": "image", "mimeType": i.file.mime_type, "data": i.file.data }))
            .collect()
    }

    pub fn handle_paste(
        &mut self,
        ui: &Ui<'_>,
        busy: bool,
        focused: bool,
        draft: &mut String,
        before: String,
    ) {
        if !focused || !ui.shortcut_pressed(Shortcut::command('v')) || !self.can_add(busy) {
            return;
        }
        let pasted = match clipboard_image::read() {
            Some(ClipboardPayload::ImagePng { name, bytes }) => self.add_png_bytes(name, bytes),
            Some(ClipboardPayload::Files(paths)) => {
                let imgs: Vec<PathBuf> = paths.into_iter().filter(|p| is_image_path(p)).collect();
                if imgs.is_empty() {
                    false
                } else {
                    self.queue_paths(ui, imgs);
                    true
                }
            }
            None => false,
        };
        if pasted {
            *draft = before;
            ui.waker().wake();
        }
    }

    pub fn add_png_bytes(&mut self, name: String, bytes: Vec<u8>) -> bool {
        if self.files.len() >= LIMIT {
            self.error = Some(format!("最多添加 {LIMIT} 张图片。"));
            return true;
        }
        let thumb = Bitmap::from_png(&bytes).ok();
        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        match attachments::store_attachment(name, b64) {
            Ok(file) if file.data.is_some() => {
                self.files.push(ComposerImage { file, thumb });
                self.error = None;
            }
            Ok(file) => self.error = Some(format!("{} 不是支持的图片。", file.name)),
            Err(reason) => self.error = Some(reason),
        }
        true
    }

    fn queue_paths(&mut self, ui: &Ui<'_>, paths: Vec<PathBuf>) {
        let take = LIMIT.saturating_sub(self.files.len());
        let paths: Vec<PathBuf> = paths.into_iter().take(take).collect();
        if paths.is_empty() {
            return;
        }
        self.loading = Some(Job::run(ui.waker(), move || {
            paths
                .into_iter()
                .map(|path| {
                    let raw = std::fs::read(&path).ok();
                    let file = attachments::read_attachment(path.to_string_lossy().into_owned())?;
                    if file.data.is_none() {
                        return Err(format!("{} 不是支持的图片。", file.name));
                    }
                    let thumb = raw.as_deref().and_then(|b| Bitmap::from_png(b).ok());
                    Ok(ComposerImage { file, thumb })
                })
                .collect()
        }));
        self.error = None;
    }

    pub fn poll_and_tray(&mut self, ui: &mut Ui<'_>, key: impl std::hash::Hash + Copy, busy: bool) {
        if let Some(paths) = ui.file_dialog_result(key) {
            self.queue_paths(ui, paths.to_vec());
        } else if !ui.dropped_files().is_empty() && self.can_add(busy) {
            let imgs: Vec<PathBuf> = ui
                .dropped_files()
                .iter()
                .filter(|p| is_image_path(p))
                .cloned()
                .collect();
            if !imgs.is_empty() {
                self.queue_paths(ui, imgs);
            }
        }
        if let Some(result) = self.loading.as_ref().and_then(Job::poll) {
            self.loading = None;
            match result {
                Ok(files) => self.files.extend(files),
                Err(reason) => self.error = Some(reason),
            }
        }
        let loading = self.loading();
        if !self.files.is_empty() || loading {
            render_tray(&mut self.files, loading, ui, busy);
        }
        if let Some(error) = &self.error {
            let color = skin::palette(ui.theme().is_dark()).error;
            ui.row().px(skin::layout().gutter).pt(4.0).children(|ui| {
                ui.text(error).text_color(color).text_sm().w_fill();
            });
        }
    }
}
