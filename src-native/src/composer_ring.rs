use std::f32::consts::{FRAC_PI_2, TAU};

use cpui::{Align, Color, Place, Rect, Side, Stroke, Ui};

use crate::{chat::Chat, skin};

pub fn context_ring(chat: &Chat, ui: &mut Ui<'_>) {
    let Some(model) = &chat.model else {
        return;
    };
    let total = chat
        .current_context_window()
        .unwrap_or(model.context_window)
        .max(1);
    let used = chat
        .context_usage
        .map(|(t, _)| t)
        .filter(|&t| t > 0 || !chat.busy())
        .unwrap_or_else(|| {
            let msg_chars: usize = chat
                .messages
                .iter()
                .chain(chat.ui.live_rounds.iter())
                .map(|m| m.text.len() + m.thinking.len())
                .sum();
            let live_chars = chat.prompt.as_deref().map_or(0, str::len)
                + chat.stream.len()
                + chat.thinking_stream.len()
                + chat.draft.len();
            (msg_chars + live_chars) as u64 / 3
        })
        .min(total);
    let ratio = (used as f32 / total as f32).clamp(0.0, 1.0);
    let percent = (ratio * 100.0).round() as u32;
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let track =
        Color::hex(if dark { 0xffffff } else { 0x000000 }).alpha(if dark { 0.18 } else { 0.14 });
    let fill = if percent >= 95 {
        colors.diff_del
    } else if percent >= 80 {
        Color::hex(if dark { 0xf59e0b } else { 0xd97706 })
    } else {
        Color::hex(if dark { 0xffffff } else { 0x000000 }).alpha(if dark { 0.56 } else { 0.48 })
    };
    let (_, trigger) = ui
        .row()
        .w(22.0)
        .h(22.0)
        .center()
        .offset(0.0, 0.5)
        .rounded(11.0)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.canvas(16.0, 16.0).passive().paint(move |p| {
                let s = 16.0 / 18.0;
                let (cx, cy, r, sw) = (9.0 * s, 9.0 * s, 6.5 * s, 2.2 * s);
                p.strokes(&[Stroke::Circle(cx, cy, r)], sw, track);
                if ratio > 0.004 {
                    let end = -FRAC_PI_2 + TAU * ratio.min(0.999);
                    p.strokes(&[Stroke::Arc(cx, cy, r, -FRAC_PI_2, end)], sw, fill);
                }
            });
        });
    let shown = ui.animate("ctx-ring-tip", if trigger.hovered() { 1.0 } else { 0.0 });
    if shown > 0.01 {
        let anchor = trigger.rect();
        let place = Place::Anchored {
            anchor: Rect::new(anchor.x, anchor.y - 4.0, anchor.w, anchor.h),
            side: Side::Top,
            align: Align::Center,
        };
        ui.overlay(place)
            .px(12.0)
            .py(8.0)
            .gap(1.0)
            .items_center()
            .rounded(12.0)
            .border(1, Color::hex(0xffffff).alpha(0.12))
            .bg(Color::hex(if dark { 0x262626 } else { 0x1a1a1a }))
            .shadow_md()
            .opacity(shown)
            .offset(0.0, (1.0 - shown) * 4.0)
            .children(|ui| {
                let ink = Color::hex(0xffffff);
                ui.text("上下文窗口").text_color(ink.alpha(0.82));
                ui.text(format!("{percent}% 已用"))
                    .font_medium()
                    .text_color(ink);
                ui.text(format!(
                    "已用 {} 标记，共 {}",
                    compact_tokens(used),
                    compact_tokens(total)
                ))
                .text_color(ink.alpha(0.9));
            });
    }
}

fn compact_tokens(n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
    if n >= 1_000_000 {
        let m = n as f64 / 1_000_000.0;
        if (m - m.round()).abs() < 0.05 {
            format!("{}M", m.round() as u64)
        } else {
            format!("{m:.1}M")
        }
    } else if n >= 10_000 {
        format!("{}k", (n as f64 / 1000.0).round() as u64)
    } else if n >= 1_000 {
        format!(
            "{}k",
            format!("{:.1}", n as f64 / 1000.0).trim_end_matches(".0")
        )
    } else {
        n.to_string()
    }
}
