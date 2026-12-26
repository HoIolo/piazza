use cpui::{Color, CursorIcon, Font, FontWeight, Rect, Sizing, Stroke, Ui};

use crate::{
    chat::Chat, chat_ui::motion, composer_ring::compact_tokens, context_window, skin,
    skin_tokens::px,
};

/// Keep the runtime's native size selectable even when it falls between presets.
fn sizes(chat: &Chat, current: u64) -> Vec<(u64, String)> {
    let native = chat.model.as_ref().and_then(|m| {
        chat.models
            .iter()
            .map(|(_, item)| item)
            .find(|item| item.provider == m.provider && item.id == m.id)
            .map(|item| item.context_window)
    });
    let mut sizes = context_window::CHOICES.map(|(n, _)| n).to_vec();
    sizes.extend(
        [current, native.unwrap_or_default()]
            .into_iter()
            .filter(|&n| n > 0),
    );
    sizes.sort_unstable();
    sizes.dedup();
    sizes.into_iter().map(|n| (n, compact_tokens(n))).collect()
}

pub fn context_pills(ui: &mut Ui<'_>, chat: &Chat, current: u64) -> Option<u64> {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let choices = sizes(chat, current);
    let policy = chat.active_context_policy();
    let threshold = policy.and_then(|p| p.threshold());
    let used = chat.context_usage.map(|(tokens, _)| tokens);
    let over = used
        .zip(threshold)
        .is_some_and(|(used, limit)| used > limit);
    let active_idx = choices.iter().position(|&(v, _)| v == current);
    let target = active_idx.unwrap_or(0) as f32 / (choices.len() - 1) as f32;
    let slide = ui.animate("ctx-pill-slide", target);
    let shown = ui.animate(
        "ctx-pill-show",
        if active_idx.is_some() { 1.0 } else { 0.0 },
    );
    let font = Font::ui(px("fs-code")).weight(FontWeight::MEDIUM);
    let line_h = ui.line_height(px("fs-code"));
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
            ui.text(if current > 0 {
                format!("上下文 {}", compact_tokens(current))
            } else {
                "上下文".into()
            })
            .text_size(px("fs-code"))
            .font_medium()
            .text_color(colors.secondary);
            ui.spacer();
            if policy.is_some() {
                ui.text(threshold.map_or_else(
                    || "自动压缩已关闭".into(),
                    |limit| format!("超过 {} 自动压缩", compact_tokens(limit)),
                ))
                .text_size(px("fs-code"))
                .text_color(if over {
                    colors.orange_access
                } else {
                    colors.secondary
                });
            }
        });
        ui.reveal_height("context-warning", over, motion::ease, |ui| {
            if let Some(used) = used {
                ui.row().w_fill().px(skin::layout().tiny).children(|ui| {
                    ui.text(format!("已用 {}，发送前将先压缩", compact_tokens(used)))
                        .w_fill()
                        .text_size(px("fs-code"))
                        .text_color(colors.orange_access);
                });
            }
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
                        .clamp(0.0, (choices.len() - 1) as f32) as usize
                })
            });
            let hovered = hovered.flatten();
            for (i, (_, label)) in choices.iter().enumerate() {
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
                .clamp(0.0, (choices.len() - 1) as f32) as usize;
            picked = (choices[idx].0 != current).then_some(choices[idx].0);
        }
    });
    picked
}
