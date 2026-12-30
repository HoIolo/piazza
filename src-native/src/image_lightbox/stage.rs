use cpui::{Bitmap, CursorIcon, Place, Response, Ui};

use crate::skin;

#[derive(Default)]
pub(super) struct StageState {
    pub zoom: f32,
    pub pan: (f32, f32),
    pub drag_start: Option<((f32, f32), (f32, f32))>,
    pub did_drag: bool,
}

impl StageState {
    pub fn reset(&mut self) {
        (self.zoom, self.pan, self.drag_start, self.did_drag) = (1.0, (0.0, 0.0), None, false);
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.25, 8.0);
        if self.zoom <= 1.01 {
            self.pan = (0.0, 0.0);
        }
    }

    pub fn render_layers(
        ui: &mut Ui<'_>,
        bitmap: &Bitmap,
        (index, total): (usize, usize),
        zoom: f32,
        pan: (f32, f32),
        alpha: f32,
        open: bool,
    ) -> (f32, Response, Response) {
        let colors = skin::palette(ui.theme().is_dark());
        let (win_w, win_h) = ui.window_size();
        let (iw, ih) = bitmap.size();
        let (bw, bh) = (iw.max(1) as f32, ih.max(1) as f32);
        let pad_x = if total > 1 { 80.0 } else { 24.0 };
        let (aw, ah) = ((win_w - pad_x * 2.0).max(80.0), (win_h - 96.0).max(80.0));
        let fit = (aw / bw).min(ah / bh).min(1.0);
        let s = fit * zoom * (0.96 + 0.04 * alpha);
        let (dw, dh) = ((bw * s).round().max(24.0), (bh * s).round().max(24.0));
        let bg_alpha = if ui.theme().is_dark() { 0.86 } else { 0.84 };
        let (_, backdrop) = ui
            .overlay(Place::Exact(0.0, 0.0))
            .size(win_w, win_h)
            .opacity(alpha)
            .disabled(!open)
            .bg(colors.canvas.alpha(bg_alpha))
            .children_with_response(|_| {});
        let (ix, iy) = ((win_w - dw) * 0.5 + pan.0, 72.0 + (ah - dh) * 0.5 + pan.1);
        let fade = ui.animate_from(
            ("lightbox-image", index),
            0.0,
            1.0,
            crate::skin_motion::fast_motion_factor(),
        );
        let (_, img) = ui
            .overlay(Place::Exact(ix, iy))
            .size(dw, dh)
            .rounded(8.0)
            .opacity(alpha * fade)
            .disabled(!open)
            .shadow(32, 8, colors.popover_shadow)
            .children_with_response(|ui| {
                ui.image(bitmap).size(dw, dh).passive();
            });
        (fit, backdrop, img)
    }

    /// Returns `true` if clicking the blank backdrop should close the lightbox.
    pub fn handle_input(&mut self, ui: &mut Ui<'_>, backdrop: &Response, img: &Response) -> bool {
        let scroll = ui.input().scroll;
        if scroll.abs() > 0.1 {
            let factor = if scroll < 0.0 { 1.12 } else { 1.0 / 1.12 };
            self.set_zoom(self.zoom * factor);
        }
        let (ptr, down) = (ui.pointer(), ui.input().down);
        if ui.input().pressed
            && (img.hovered() || self.zoom > 1.0)
            && let Some(p) = ptr
        {
            self.drag_start = Some((p, self.pan));
            self.did_drag = false;
        }
        if down && let (Some((start, origin)), Some(p)) = (self.drag_start, ptr) {
            let (dx, dy) = (p.0 - start.0, p.1 - start.1);
            if dx.hypot(dy) > 4.0 {
                self.did_drag = true;
            }
            if self.zoom > 1.01 {
                self.pan = (origin.0 + dx, origin.1 + dy);
            }
        }
        if !down {
            self.drag_start = None;
        }
        if self.zoom > 1.01 && (img.hovered() || backdrop.hovered()) {
            ui.set_cursor(CursorIcon::Pointer);
        }
        backdrop.hovered() && backdrop.clicked() && !img.hovered() && !self.did_drag
    }
}
