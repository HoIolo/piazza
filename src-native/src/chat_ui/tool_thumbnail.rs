use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, LazyLock, OnceLock, Weak, mpsc},
};

use base64::Engine;
use cpui::{Bitmap, CursorIcon, IconName, Ui, Waker};

use super::types::MessageImage;
use crate::{
    image_lightbox::{self, LightboxImage},
    skin,
};

const WIDTH: f32 = 108.0;
const HEIGHT: f32 = 82.0;
const RADIUS: f32 = 8.0;
type Thumb = Arc<OnceLock<Option<Bitmap>>>;
type Job = (Weak<String>, Thumb, Waker);

// Retain only small previews, never the source image or the chat. A single worker
// serializes the decodes so a long screenshot sequence cannot spike memory usage.
thread_local! {
    static PREVIEWS: RefCell<HashMap<usize, (Weak<String>, Thumb)>> = RefCell::new(HashMap::new());
}

pub(crate) fn trim_cache() {
    PREVIEWS.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.clear();
        cache.shrink_to_fit();
    });
}

static JOBS: LazyLock<mpsc::Sender<Job>> = LazyLock::new(|| {
    let (send, receive) = mpsc::channel::<Job>();
    std::thread::Builder::new()
        .name("image-thumbnails".into())
        .spawn(move || {
            for (data, slot, wake) in receive {
                let Some(encoded) = data.upgrade() else {
                    continue;
                };
                let thumb = decode(&encoded).map(|(_, bitmap)| {
                    image_lightbox::thumb::rounded_cover(
                        &bitmap,
                        2 * (WIDTH as u32 - 2),
                        2 * (HEIGHT as u32 - 2),
                        2.0 * (RADIUS - 1.0),
                    )
                });
                let _ = slot.set(thumb);
                wake.wake();
            }
        })
        .expect("thumbnail worker");
    send
});

fn decode(data: &str) -> Option<(Vec<u8>, Bitmap)> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    let bitmap = if raw.starts_with(&[0xff, 0xd8]) {
        Bitmap::from_jpeg(&raw)
    } else {
        Bitmap::from_png(&raw)
    }
    .ok()?;
    Some((raw, bitmap))
}

fn thumbnail(ui: &Ui<'_>, data: &Arc<String>) -> Thumb {
    PREVIEWS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let key = Arc::as_ptr(data) as usize;
        if let Some((_, thumb)) = cache.get(&key) {
            return thumb.clone();
        }
        if cache.len() >= 64 {
            cache.retain(|_, (source, _)| source.strong_count() > 0);
        }
        let slot = Thumb::default();
        let weak = Arc::downgrade(data);
        if JOBS.send((weak.clone(), slot.clone(), ui.waker())).is_err() {
            let _ = slot.set(None);
        }
        cache.insert(key, (weak, slot.clone()));
        slot
    })
}

pub(super) fn render(ui: &mut Ui<'_>, image: &MessageImage, index: usize) {
    let colors = skin::palette(ui.theme().is_dark());
    let data = crate::history_images::resolve(image);
    let slot = if data.is_empty() {
        Thumb::default()
    } else {
        thumbnail(ui, &data)
    };
    let ready = slot.get();
    let fade = ui.animate("thumbnail", f32::from(ready.is_some()));
    let (_, card) = ui
        .row()
        .size(WIDTH, HEIGHT)
        .p(1.0)
        .center()
        .rounded(RADIUS)
        .bg(colors.surface)
        .border(1, colors.border)
        .hover(|s| s.border(1, colors.border_strong))
        .as_button(format!("查看第 {} 张图像", index + 1), None)
        .children_with_response(|ui| {
            if let Some(Some(bitmap)) = ready {
                ui.row().opacity(fade).children(|ui| {
                    ui.image(bitmap).size(WIDTH - 2.0, HEIGHT - 2.0).passive();
                });
            } else {
                ui.icon(IconName::Image)
                    .size(18)
                    .text_color(colors.tertiary)
                    .passive();
            }
        });
    if card.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if card.clicked()
        && let Some((raw_bytes, bitmap)) = decode(&data)
    {
        let ext = if raw_bytes.starts_with(&[0xff, 0xd8]) {
            "jpg"
        } else {
            "png"
        };
        let name = format!("image-{}.{ext}", index + 1);
        image_lightbox::open(
            vec![LightboxImage {
                name,
                bitmap,
                raw_bytes,
            }],
            0,
        );
    }
}
