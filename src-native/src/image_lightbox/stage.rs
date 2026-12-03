use cpui::{CursorIcon, Response, Ui};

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

    pub fn fit_metrics(
        win: (f32, f32),
        img: (u32, u32),
        total: usize,
        zoom: f32,
        alpha: f32,
    ) -> (f32, f32, f32, f32) {
        let (bw, bh) = (img.0.max(1) as f32, img.1.max(1) as f32);
        let pad_x = if total > 1 { 80.0 } else { 24.0 };
        let (aw, ah) = ((win.0 - pad_x * 2.0).max(80.0), (win.1 - 96.0).max(80.0));
        let fit = (aw / bw).min(ah / bh).min(1.0);
        let s = fit * zoom * (0.96 + 0.04 * alpha);
        (
            fit,
            (bw * s).round().max(24.0),
            (bh * s).round().max(24.0),
            ah,
        )
    }

    /// Returns `true` if clicking the blank backdrop should close the lightbox.
    pub fn handle_input(&mut self, ui: &mut Ui<'_>, backdrop: &Response, img: &Response) -> bool {
        let scroll = ui.input().scroll;
        if scroll.abs() > 0.1 {
            let factor = if scroll > 0.0 { 1.12 } else { 1.0 / 1.12 };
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
