use cpui::{Color, Rect, Response, Sizing, Ui};

/// Layer-0 top/bottom scroll edge fades rendered inside the caller's `ui.stack()` so they
/// stay clipped to the scroll box and never paint above floating popovers or menus.
pub fn fade_edges_in_stack(
    ui: &mut Ui<'_>,
    scroll: &Response,
    height: f32,
    bg: Color,
    inset_x: f32,
) {
    let Some((offset, viewport, extent)) = ui.scroll_metrics(scroll) else {
        return;
    };
    if viewport <= 0.0 {
        return;
    }
    let height = height.min(viewport / 2.0);
    if height < 1.0 {
        return;
    }
    if offset > 1.0 {
        fade_in_stack(ui, height, bg, inset_x, true);
    }
    if extent - viewport - offset > 1.0 {
        fade_in_stack(ui, height, bg, inset_x, false);
    }
}

fn fade_in_stack(ui: &mut Ui<'_>, height: f32, bg: Color, inset_x: f32, top: bool) {
    let rows = (height.round() as usize).max(1);
    let height = rows as f32;
    let row = ui.row().w_fill().h(height).px(inset_x);
    let row = if top { row.self_start() } else { row.self_end() };
    row.children(|ui| {
        ui.canvas(Sizing::FILL, height).passive().paint(move |p| {
            let w = p.size().0;
            for i in 0..rows {
                let progress = (i as f32 + 0.5) / height;
                let u = if top { 1.0 - progress } else { progress };
                let alpha = u * u * (3.0 - 2.0 * u);
                p.rect(Rect::new(0.0, i as f32, w, 1.0), bg.alpha(alpha));
            }
        });
    });
}
