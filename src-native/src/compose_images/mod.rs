mod load;
#[cfg(test)]
mod tests;
mod tray;

use std::path::PathBuf;

use base64::Engine;
use cpui::{FileDialog, Shortcut, Ui};
use load::{is_image_path, load_paths};
use serde_json::{Value, json};
use tray::{ComposerImage, make_image, render_tray};

use crate::{
    attachments,
    background::Job,
    chat_ui::types::MessageImage,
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
    pub(crate) fn estimated_bytes(&self) -> usize {
        self.files
            .iter()
            .map(|item| {
                let decoded: usize = item
                    .full
                    .iter()
                    .chain(&item.thumb)
                    .map(|bitmap| {
                        let (w, h) = bitmap.size();
                        w as usize * h as usize * 4
                    })
                    .sum();
                decoded
                    + item.raw_bytes.capacity()
                    + item.file.data.as_ref().map_or(0, String::capacity)
            })
            .sum()
    }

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
    pub fn can_add(&self, _busy: bool) -> bool {
        !self.loading() && self.files.len() < LIMIT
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

    pub fn message_images(&self) -> Vec<MessageImage> {
        self.files
            .iter()
            .filter_map(|i| {
                Some(MessageImage {
                    history_ref: None,
                    mime_type: i.file.mime_type?.to_owned(),
                    data: i.file.data.clone()?.into(),
                })
            })
            .collect()
    }

    pub fn handle_paste(
        &mut self,
        ui: &Ui<'_>,
        busy: bool,
        focused: bool,
        pasted: bool,
        draft: &mut String,
        before: String,
    ) {
        let paste = pasted || ui.input().shortcuts.contains(&Shortcut::command('v'));
        if !focused || !paste || !self.can_add(busy) {
            return;
        }
        let pasted = match clipboard_image::read() {
            Some(ClipboardPayload::ImagePng { name, bytes }) => self.add_png_bytes(name, bytes),
            Some(ClipboardPayload::Files(paths)) => {
                let imgs: Vec<PathBuf> = paths.into_iter().filter(|p| is_image_path(p)).collect();
                !imgs.is_empty() && {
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
        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        match attachments::store_attachment(name, b64) {
            Ok(file) if file.data.is_some() => {
                self.files.push(make_image(file, bytes));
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
        self.loading = Some(Job::run(ui.waker(), move || load_paths(paths)));
        self.error = None;
    }

    pub fn poll_and_tray(&mut self, ui: &mut Ui<'_>, key: impl std::hash::Hash + Copy, busy: bool) {
        if let Some(paths) = ui.file_dialog_result(key) {
            self.queue_paths(ui, paths.to_vec());
        } else if !ui.dropped_files().is_empty() && self.can_add(busy) {
            let imgs = ui
                .dropped_files()
                .iter()
                .filter(|p| is_image_path(p))
                .cloned()
                .collect();
            self.queue_paths(ui, imgs);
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
            render_tray(&mut self.files, loading, ui);
        }
        if let Some(error) = &self.error {
            let color = skin::palette(ui.theme().is_dark()).error;
            ui.row().px(skin::layout().gutter).pt(4.0).children(|ui| {
                ui.text(error).text_color(color).text_sm().w_fill();
            });
        }
    }
}
