use cpui::{Color, CursorIcon, Font, FontWeight, Rect, Sizing, Stroke, Ui};

use crate::{context_window, skin};

/// Exact React ModelControls context window segmented pills (200k / 500k / 1M) with sliding thumb.
pub fn context_pills(ui: &mut Ui<'_>, current: u64) -> Option<u64> {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let choices = context_window::CHOICES;
    let active_idx = choices.iter().position(|&(v, _)| v == current);
    let target = active_idx.unwrap_or(0) as f32 / (choices.len() - 1) as f32;
    let slide = ui.animate("ctx-pill-slide", target);
    let shown = ui.animate(
        "ctx-pill-show",
        if active_idx.is_some() { 1.0 } else { 0.0 },
    );
    let font = Font::ui(12.0).weight(FontWeight::MEDIUM);
    let line_h = ui.line_height(12.0);
    // Pre-composite against popover_bg so the rounded thumb stays opaque and corner-artifact-free.
    let track_bg = colors
        .popover_bg
        .mix(colors.bubble.alpha(1.0), colors.bubble.a);
    let thumb_bg = if dark {
        track_bg.mix(Color::hex(0xffffff), 0.14)
    } else {
        colors.surface
    };
    let track_rim = colors.border.alpha(colors.border.a * 0.65);
    let pointer_x = ui.input().pointer.map(|(x, _)| x);
    let (mut picked, mut track_w) = (None, 238.0_f32);
    ui.column().w_fill().p(4.0).gap(6.0).children(|ui| {
        ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
            p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), colors.border);
        });
        ui.row().w_fill().px(4.0).items_center().children(|ui| {
            ui.text("上下文")
                .text_size(12.0)
                .font_medium()
                .text_color(colors.secondary);
            ui.spacer();
            ui.text("80% 自动压缩")
                .text_size(12.0)
                .text_color(colors.tertiary);
        });
        let resp = ui.canvas(Sizing::FILL, 32.0).paint(|p| {
            let (w, h) = p.size();
            track_w = w;
            if w <= 12.0 {
                return;
            }
            p.rounded(Rect::new(0.0, 0.0, w, h), 10.0, track_bg);
            let outer = Stroke::rounded_rect(Rect::new(0.5, 0.5, w - 1.0, h - 1.0), 9.5);
            p.strokes(&outer, 0.6, track_rim);
            let pill_w = (w - 6.0) / choices.len() as f32;
            if shown > 0.01 {
                let tx = 3.0 + slide * (choices.len() - 1) as f32 * pill_w;
                let sh = Color::hex(0x000000).alpha((if dark { 0.35 } else { 0.12 }) * shown);
                p.rounded(Rect::new(tx, 4.0, pill_w, h - 6.0), 7.0, sh);
                p.rounded(
                    Rect::new(tx, 3.0, pill_w, h - 6.0),
                    7.0,
                    thumb_bg.alpha(shown),
                );
                if !dark {
                    let rim = Stroke::rounded_rect(
                        Rect::new(tx + 0.25, 3.25, pill_w - 0.5, h - 6.5),
                        6.75,
                    );
                    p.strokes(&rim, 0.5, colors.border.alpha(colors.border.a * shown));
                }
            }
            let hovered = p.response().hovered().then(|| {
                pointer_x.map(|px| {
                    ((px - p.response().rect().x - 3.0) / pill_w)
                        .floor()
                        .clamp(0.0, 2.0) as usize
                })
            });
            let hovered = hovered.flatten();
            for (i, &(_, label)) in choices.iter().enumerate() {
                let fg = if active_idx == Some(i) || hovered == Some(i) {
                    colors.primary
                } else {
                    colors.tertiary
                };
                let lx = 3.0 + i as f32 * pill_w + (pill_w - p.measure(font, label)) * 0.5;
                p.text(font, (lx, (h - line_h) * 0.5), label, fg);
            }
        });
        if resp.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if resp.clicked()
            && track_w > 12.0
            && let Some((px, _)) = ui.input().pointer
        {
            let pill_w = (track_w - 6.0) / choices.len() as f32;
            let idx = ((px - resp.rect().x - 3.0) / pill_w)
                .floor()
                .clamp(0.0, 2.0) as usize;
            picked = Some(choices[idx].0);
        }
    });
    picked
}
