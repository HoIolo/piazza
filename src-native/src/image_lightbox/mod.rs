mod stage;
#[cfg(test)]
mod tests;
pub mod thumb;
mod toolbar;
mod zoom_menu;

use std::cell::RefCell;

use cpui::{Bitmap, Key, Place, Ui};
use stage::StageState;

use crate::{chat_ui::motion::ease_out, skin, skin_tokens::motion_factor};

#[derive(Clone)]
pub struct LightboxImage {
    pub name: String,
    pub bitmap: Bitmap,
    pub raw_bytes: Vec<u8>,
}

#[derive(Default)]
struct State {
    open: bool,
    just_opened: bool,
    images: Vec<LightboxImage>,
    index: usize,
    stage: StageState,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        stage: StageState { zoom: 1.0, ..StageState::default() },
        ..State::default()
    });
}

pub fn open(images: Vec<LightboxImage>, index: usize) {
    if images.is_empty() {
        return;
    }
    STATE.with(|cell| {
        let mut s = cell.borrow_mut();
        s.index = index.min(images.len() - 1);
        s.images = images;
        s.open = true;
        s.just_opened = true;
        s.stage.reset();
    });
}

#[cfg(test)]
pub fn is_open() -> bool {
    STATE.with(|cell| cell.borrow().open)
}

pub fn render(ui: &mut Ui<'_>) {
    let (open, has_images) = STATE.with(|c| {
        let s = c.borrow();
        (s.open, !s.images.is_empty())
    });
    if !has_images {
        return;
    }
    let alpha = ui.animate_curve(
        "image-lightbox-open",
        f32::from(open),
        motion_factor("dur-base"),
        ease_out,
    );
    if alpha <= 0.01 && !open {
        STATE.with(|c| c.borrow_mut().images.clear());
        return;
    }
    if open && ui.take_key(Key::Escape) {
        close();
        return;
    }
    let (win_w, win_h) = ui.window_size();
    let (index, total, image, zoom, pan) = STATE.with(|c| {
        let s = c.borrow();
        let idx = s.index.min(s.images.len().saturating_sub(1));
        (
            idx,
            s.images.len(),
            s.images[idx].clone(),
            s.stage.zoom,
            s.stage.pan,
        )
    });
    if open && total > 1 {
        if ui.take_key(Key::Left) && index > 0 {
            step_to(index - 1);
        } else if ui.take_key(Key::Right) && index + 1 < total {
            step_to(index + 1);
        }
    }
    if let Some(paths) = ui.file_dialog_result("lightbox-save")
        && let Some(path) = paths.first()
    {
        let _ = std::fs::write(path, &image.raw_bytes);
    }

    let colors = skin::palette(ui.theme().is_dark());
    let (fit_scale, draw_w, draw_h, avail_h) =
        StageState::fit_metrics((win_w, win_h), image.bitmap.size(), total, zoom, alpha);
    let bg_alpha = if ui.theme().is_dark() { 0.86 } else { 0.84 };
    let (_, backdrop) = ui
        .overlay(Place::Exact(0.0, 0.0))
        .size(win_w, win_h)
        .opacity(alpha)
        .disabled(!open)
        .bg(colors.canvas.alpha(bg_alpha))
        .children_with_response(|_| {});
    let (img_x, img_y) = (
        (win_w - draw_w) * 0.5 + pan.0,
        72.0 + (avail_h - draw_h) * 0.5 + pan.1,
    );
    let (_, img_resp) = ui
        .overlay(Place::Exact(img_x, img_y))
        .size(draw_w, draw_h)
        .rounded(8.0)
        .opacity(alpha)
        .disabled(!open)
        .shadow(32, 8, colors.popover_shadow)
        .children_with_response(|ui| {
            ui.image(&image.bitmap).size(draw_w, draw_h).passive();
        });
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
    } else if act.step != 0 {
        step_to((index as i32 + act.step).clamp(0, total.saturating_sub(1) as i32) as usize);
    }
}

fn close() {
    STATE.with(|c| {
        let mut s = c.borrow_mut();
        (s.open, s.stage.drag_start) = (false, None);
    });
}

fn step_to(index: usize) {
    STATE.with(|c| {
        let mut s = c.borrow_mut();
        (s.index, s.stage) = (
            index,
            StageState {
                zoom: 1.0,
                ..StageState::default()
            },
        );
    });
}
