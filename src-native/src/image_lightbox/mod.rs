mod gallery;
mod stage;
#[cfg(test)]
mod tests;
pub mod thumb;
mod toolbar;
mod zoom_menu;

use std::{cell::RefCell, sync::Arc};

use cpui::{Bitmap, Key, Ui};
use gallery::Gallery;
pub(crate) use gallery::decode;
use stage::StageState;

use crate::{chat_ui::motion::ease_out, skin_tokens::motion_factor};

pub struct LightboxImage {
    pub name: String,
    pub bitmap: Bitmap,
    pub raw_bytes: Vec<u8>,
}

#[derive(Default)]
struct State {
    open: bool,
    just_opened: bool,
    gallery: Option<Gallery>,
    stage: StageState,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        stage: StageState { zoom: 1.0, ..StageState::default() },
        ..State::default()
    });
}

pub fn open(images: Vec<LightboxImage>, index: usize) {
    show(Gallery::ready(images, index));
}

pub(crate) fn open_encoded(images: Vec<(usize, Arc<String>)>, clicked: usize) {
    show(Gallery::encoded(images, clicked));
}

fn show(gallery: Option<Gallery>) {
    let Some(gallery) = gallery else { return };
    STATE.with(|cell| {
        let mut s = cell.borrow_mut();
        s.gallery = Some(gallery);
        s.open = true;
        s.just_opened = true;
        s.stage.reset();
    });
}

pub fn is_active() -> bool {
    STATE.with_borrow(|s| s.gallery.is_some())
}

#[cfg(test)]
pub fn is_open() -> bool {
    STATE.with(|cell| cell.borrow().open)
}

pub fn render(ui: &mut Ui<'_>) {
    let open = STATE.with_borrow(|s| s.open);
    let alpha = ui.animate_curve(
        "image-lightbox-open",
        f32::from(open),
        motion_factor("dur-base"),
        ease_out,
    );
    if alpha <= 0.01 && !open {
        STATE.with_borrow_mut(|s| s.gallery = None);
        return;
    }
    let Some((index, total, image, zoom, pan)) = STATE.with_borrow(|s| {
        let g = s.gallery.as_ref()?;
        Some((
            g.index,
            g.len(),
            g.current.clone(),
            s.stage.zoom,
            s.stage.pan,
        ))
    }) else {
        return;
    };
    if open && ui.take_key(Key::Escape) {
        close();
        ui.request_repaint();
    }
    if let Some(paths) = ui.file_dialog_result("lightbox-save")
        && let Some(path) = paths.first()
    {
        let _ = std::fs::write(path, &image.raw_bytes);
    }
    let (fit_scale, backdrop, img_resp) =
        StageState::render_layers(ui, &image.bitmap, (index, total), zoom, pan, alpha, open);
    let skip_click = STATE.with(|c| std::mem::take(&mut c.borrow_mut().just_opened));
    if open
        && !skip_click
        && STATE.with(|c| c.borrow_mut().stage.handle_input(ui, &backdrop, &img_resp))
    {
        close();
    }
    let act = toolbar::render_chrome(
        ui,
        index,
        total,
        fit_scale * zoom,
        fit_scale,
        alpha,
        &image.name,
    );
    if act.close {
        close();
    } else if act.fit {
        STATE.with(|c| c.borrow_mut().stage.set_zoom(1.0));
    } else if let Some(z) = act.zoom_to {
        STATE.with(|c| c.borrow_mut().stage.set_zoom(z));
    } else if open && total > 1 {
        let step = if ui.take_key(Key::Left) {
            -1
        } else if ui.take_key(Key::Right) {
            1
        } else {
            act.step
        };
        if step != 0 {
            STATE.with_borrow_mut(|s| {
                if let Some(g) = &mut s.gallery
                    && g.step(step)
                {
                    s.stage.reset();
                }
            });
            ui.request_repaint();
        }
    }
}

fn close() {
    STATE.with(|c| {
        let mut s = c.borrow_mut();
        (s.open, s.stage.drag_start) = (false, None);
    });
}
