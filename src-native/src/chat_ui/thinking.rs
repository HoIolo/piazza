use cpui::{Font, Rect, TextFade, Ui};

use super::{motion, state::UiState};
use crate::skin;

/// Single-line active thinking row: smooth sweeping shimmer `正在思考` + 1px divider +
/// latest non-empty line keyed by line start (so only actual newlines trigger the slide-in
/// transition, while deltas on the same line stream smoothly with a soft misty leading edge).
pub fn render_active(ui: &mut Ui<'_>, state: &mut UiState, key: &str, content: &str) {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let (line_start, preview) = latest_line(content);
    let hi = colors.primary.alpha(if dark { 0.94 } else { 0.96 });
    let div_color = colors.border;
    let total_w = ui.available_width();
    let label_w = ui.text_width(Font::ui(14.0), "正在思考");
    let preview_w = (total_w - label_w - layout.small * 2.0 - 1.0).max(0.0);

    ui.row()
        .w_fill()
        .min_h(22.0)
        .gap(layout.small)
        .items_center()
        .children(|ui| {
            motion::shimmer_text(ui, "正在思考", 14.0, colors.tertiary, hi);
            if !preview.is_empty() {
                ui.canvas(1.0, 14.0).passive().paint(move |p| {
                    p.rect(Rect::new(0.0, 0.0, 1.0, 14.0), div_color);
                });
                let enter = ui.animate_from(("th-line", key, line_start), 0.0, 1.0, 0.72);
                let line_key = format!("{key}:{line_start}");
                let revealed = state
                    .stream_reveal
                    .advance(ui, &line_key, preview, true, true);
                let shown_w = ui.text_width(Font::ui(14.0), revealed.text);
                let target_scroll = (shown_w - preview_w).max(0.0);
                let scroll_x =
                    state
                        .stream_reveal
                        .thinking_scroll(ui, key, line_start, target_scroll);
                let left_fade = if scroll_x > 0.5 {
                    scroll_x.min(28.0)
                } else {
                    0.0
                };
                let shown_chars = revealed.text.chars().count() as f32;
                let fade = if revealed.mist_chars > 0.001 {
                    let tip = (shown_chars - revealed.tail_over).max(0.0);
                    Some(TextFade::tail(tip - revealed.mist_chars, tip).with_left(left_fade))
                } else if left_fade > 0.5 {
                    Some(TextFade::tail(shown_chars, shown_chars).with_left(left_fade))
                } else {
                    None
                };

                ui.row()
                    .w_fill()
                    .min_h(22.0)
                    .overflow_hidden()
                    .items_center()
                    .children(|ui| {
                        ui.row()
                            .opacity(enter)
                            .offset(-scroll_x, 4.0 * (1.0 - enter))
                            .children(|ui| {
                                let el = ui
                                    .text(revealed.text)
                                    .text_size(14.0)
                                    .text_color(colors.tertiary)
                                    .no_shrink();
                                if let Some(tf) = fade {
                                    el.text_fade(tf);
                                }
                            });
                    });
            }
        });
}

pub(crate) fn latest_line(content: &str) -> (usize, &str) {
    let trimmed = content.trim_end();
    if trimmed.is_empty() || trimmed.trim() == "[Reasoning redacted]" {
        return (0, "");
    }
    let start = trimmed.rfind('\n').map_or(0, |idx| idx + 1);
    (start, trimmed[start..].trim_start())
}
