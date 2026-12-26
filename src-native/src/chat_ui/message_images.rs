use std::{
    cell::RefCell,
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
};

use base64::Engine;
use cpui::{Bitmap, CursorIcon, IconName, Ui};

use super::types::MessageImage;
use crate::{
    image_lightbox::{self, LightboxImage},
    skin,
};

const THUMB_SIZE: f32 = 80.0;
const INNER_SIZE: f32 = 78.0;
const CACHE_CAP: usize = 64;

#[derive(Clone)]
struct Decoded {
    raw: std::sync::Arc<Vec<u8>>,
    full: Option<Bitmap>,
    thumb: Option<Bitmap>,
}

thread_local! {
    static CACHE: RefCell<HashMap<u64, Decoded>> = RefCell::new(HashMap::new());
}

fn decode_cached(data: &str) -> Decoded {
    let mut h = DefaultHasher::new();
    data.hash(&mut h);
    let key = h.finish();
    CACHE.with(|cell| {
        if let Some(hit) = cell.borrow().get(&key) {
            return hit.clone();
        }
        let raw = base64::engine::general_purpose::STANDARD
            .decode(data)
            .unwrap_or_default();
        let full = Bitmap::from_png(&raw).ok();
        let thumb = full
            .as_ref()
            .map(|b| image_lightbox::thumb::rounded_cover_thumb(b, 156, 16.0));
        let entry = Decoded {
            raw: std::sync::Arc::new(raw),
            full,
            thumb,
        };
        let mut map = cell.borrow_mut();
        if map.len() >= CACHE_CAP {
            map.clear();
        }
        map.insert(key, entry.clone());
        entry
    })
}

/// Exact React `MessageImages`: right-aligned 80×80 rounded thumbnails; click opens Lightbox.
pub fn render(ui: &mut Ui<'_>, images: &[MessageImage]) {
    render_mode(ui, images, true);
}

pub fn render_passive(ui: &mut Ui<'_>, images: &[MessageImage]) {
    render_mode(ui, images, false);
}

fn render_mode(ui: &mut Ui<'_>, images: &[MessageImage], interactive: bool) {
    if images.is_empty() {
        return;
    }
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let decoded: Vec<Decoded> = images
        .iter()
        .map(|img| decode_cached(&crate::history_images::resolve(img)))
        .collect();
    let mut open_idx = None;
    ui.row().justify_end().gap(layout.small).children(|ui| {
        for (idx, item) in decoded.iter().enumerate() {
            let (_, card) = ui
                .row()
                .size(THUMB_SIZE, THUMB_SIZE)
                .p(1.0)
                .center()
                .rounded(10.0)
                .border(1, colors.border_strong)
                .bg(colors.surface)
                .children_with_response(|ui| {
                    if let Some(bmp) = &item.thumb {
                        ui.image(bmp).size(INNER_SIZE, INNER_SIZE).passive();
                    } else {
                        ui.column().center().gap(4.0).children(|ui| {
                            ui.icon(IconName::Image)
                                .size(20)
                                .text_color(colors.secondary)
                                .passive();
                            ui.text("图片").text_size(11.0).text_color(colors.tertiary);
                        });
                    }
                });
            if interactive && item.full.is_some() {
                if card.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if card.clicked() {
                    open_idx = Some(idx);
                }
            }
        }
    });
    if interactive && let Some(clicked_idx) = open_idx {
        let mut gallery = Vec::new();
        let mut target = 0usize;
        for (idx, item) in decoded.into_iter().enumerate() {
            if let Some(bitmap) = item.full {
                if idx == clicked_idx {
                    target = gallery.len();
                }
                gallery.push(LightboxImage {
                    name: format!("image-{}.png", idx + 1),
                    bitmap,
                    raw_bytes: (*item.raw).clone(),
                });
            }
        }
        image_lightbox::open(gallery, target);
    }
}

pub fn icon_btn(ui: &mut Ui<'_>, icon: IconName, size: f32) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .size(24.0, 24.0)
        .center()
        .rounded(6.0)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(icon)
                .size(size)
                .text_color(colors.tertiary)
                .passive();
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}
