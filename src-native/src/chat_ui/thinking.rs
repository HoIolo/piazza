use cpui::{Rect, Ui};

use super::motion;
use crate::skin;

/// Exact React `ThinkingBlock.tsx`: shown ONLY while actively thinking — single line
/// sweeping shimmer `正在思考` + 1px divider + latest non-empty line with `next-line` slide.
pub fn render_active(ui: &mut Ui<'_>, content: &str) {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let preview = latest_line(content);
    let hi = colors.primary.alpha(if dark { 0.86 } else { 0.9 });
    let div_color = colors.border;
    ui.row()
        .w_fill()
        .min_h(22.0)
        .gap(layout.small)
        .items_center()
        .children(|ui| {
            motion::shimmer_text(ui, "正在思考", 14.0, colors.activity, hi);
            if !preview.is_empty() {
                ui.canvas(1.0, 14.0).passive().paint(move |p| {
                    p.rect(Rect::new(0.0, 0.0, 1.0, 14.0), div_color);
                });
                let key = motion::hash_str(preview);
                let t = ui.animate_from(("th-line", key), 0.0, 1.0, 0.75);
                ui.row()
                    .w_fill()
                    .opacity(t)
                    .offset(0.0, 4.0 * (1.0 - t))
                    .children(|ui| {
                        ui.text(preview)
                            .text_size(14.0)
                            .text_color(colors.tertiary)
                            .truncate()
                            .w_fill();
                    });
            }
        });
}

fn latest_line(content: &str) -> &str {
    content
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
}
