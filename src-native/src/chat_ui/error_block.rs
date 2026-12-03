use cpui::Ui;

use super::{error_text::describe_error, tool_icons::draw_alert};
use crate::skin;

/// Exact React `ErrorBlock.tsx`: neutral 20px Codex callout card with red 16px alert icon;
/// user-aborted turns render as plain secondary text without box or icon.
pub fn render(ui: &mut Ui<'_>, text: &str) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return;
    }
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let desc = describe_error(trimmed);
    if desc.aborted {
        ui.text(&desc.title)
            .text_size(14.0)
            .text_color(colors.secondary)
            .w_fill();
        return;
    }
    ui.row()
        .w_fill()
        .pt(layout.gutter)
        .pb(layout.gutter)
        .pl(20.0)
        .pr(layout.medium)
        .gap(layout.medium)
        .items_start()
        .rounded(layout.code_radius)
        .border(1, colors.border_outline)
        .bg(colors.surface)
        .shadow(2, 1, cpui::Color::hex(0x000000).alpha(0.05))
        .children(|ui| {
            ui.row().pt(2.0).children(|ui| {
                draw_alert(ui, 16.0, colors.danger_text);
            });
            ui.column().fill().gap(6.0).children(|ui| {
                ui.text(&desc.title)
                    .text_size(14.0)
                    .font_semibold()
                    .text_color(colors.primary)
                    .w_fill();
                if let Some(detail) = &desc.detail {
                    ui.text(detail)
                        .text_size(14.0)
                        .text_color(colors.secondary)
                        .w_fill()
                        .selectable();
                }
                if let Some(req_id) = &desc.request_id {
                    ui.text(format!("Request ID: {req_id}"))
                        .mono()
                        .text_size(11.0)
                        .text_color(colors.tertiary)
                        .w_fill()
                        .selectable();
                }
            });
        });
}
