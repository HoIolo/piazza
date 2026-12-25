use cpui::{Color, Place, Rect, Response, Ui};

pub fn fade_edges(ui: &mut Ui<'_>, scroll: &Response, height: f32, bg: Color) {
    let Some((offset, viewport, extent)) = ui.scroll_metrics(scroll) else {
        return;
    };
    let Some(visible) = ui
        .scroll_visible_rect(scroll)
        .filter(|rect| rect.w > 0.0 && rect.h > 0.0)
    else {
        return;
    };
    let frame = ui.scroll_rect(scroll);
    let height = height.min(visible.h / 2.0);
    if offset > 1.0 && (frame.y - visible.y).abs() < 0.5 {
        fade(ui, visible, height, bg, true);
    }
    if extent - viewport - offset > 1.0 && (frame.bottom() - visible.bottom()).abs() < 0.5 {
        fade(ui, visible, height, bg, false);
    }
}

fn fade(ui: &mut Ui<'_>, frame: Rect, height: f32, bg: Color, top: bool) {
    let rows = (height.round() as usize).max(1);
    let height = rows as f32;
    let y = if top {
        frame.y
    } else {
        frame.bottom() - height
    };
    ui.passive_overlay(Place::Exact(frame.x, y)).children(|ui| {
        ui.canvas(frame.w, height).passive().paint(move |p| {
            for i in 0..rows {
                let progress = (i as f32 + 0.5) / height;
                let u = if top { 1.0 - progress } else { progress };
                let alpha = u * u * (3.0 - 2.0 * u);
                p.rect(Rect::new(0.0, i as f32, frame.w, 1.0), bg.alpha(alpha));
            }
        });
    });
}
