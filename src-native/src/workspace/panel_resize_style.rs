use crate::skin;
use cpui::{Color, Rect};
pub(super) fn draw_handle(
    p: &mut cpui::Painter<'_>,
    height: f32,
    line: f32,
    tone: Color,
    border: Color,
    pill: f32,
) {
    let (w, h) = p.size();
    let inset = skin::layout().gutter + skin::layout().tiny;
    let span = (h - 2.0 * inset).max(0.0);
    if line > 0.0 && span > 0.0 {
        for slice in 0..32 {
            let t = slice as f32 / 32.0;
            let opacity = (t.min(1.0 - t) / 0.18).min(1.0) * line;
            p.rect(
                Rect::new((w - 1.0) / 2.0, inset + span * t, 1.0, span / 32.0),
                border.alpha(opacity * border.a),
            );
        }
    }
    p.rounded(
        Rect::new((w - 3.0) / 2.0, (h - height) / 2.0, 3.0, height),
        1.5,
        tone.alpha(tone.a * (0.45 + 0.55 * pill)),
    );
}

pub fn pill_style(dragging: bool, pill: f32, colors: &skin::Palette) -> (f32, Color) {
    let size = if dragging { 44.0 } else { 26.0 + 10.0 * pill };
    let tone = if dragging {
        colors.secondary
    } else {
        colors.activity.mix(colors.tertiary, pill)
    };
    (size, tone)
}

pub fn draw_horizontal_handle(
    p: &mut cpui::Painter<'_>,
    width: f32,
    line: f32,
    tone: Color,
    border: Color,
    pill: f32,
    opacity: f32,
) {
    let (w, h) = p.size();
    let inset = skin::layout().gutter + skin::layout().tiny;
    let span = (w - 2.0 * inset).max(0.0);
    if line > 0.0 && span > 0.0 {
        for slice in 0..32 {
            let t = slice as f32 / 32.0;
            let fade = (t.min(1.0 - t) / 0.18).min(1.0) * line;
            p.rect(
                Rect::new(inset + span * t, (h - 1.0) / 2.0, span / 32.0, 1.0),
                border.alpha(fade * border.a),
            );
        }
    }
    p.rounded(
        Rect::new((w - width) / 2.0, (h - 3.0) / 2.0, width, 3.0),
        1.5,
        tone.alpha(tone.a * (0.45 + 0.55 * pill) * opacity),
    );
}
