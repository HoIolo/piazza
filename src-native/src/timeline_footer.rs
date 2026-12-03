use cpui::{CursorIcon, IconName, Ui};

use crate::skin;

pub fn error_banner(ui: &mut Ui<'_>, error: &str) {
    let colors = skin::palette(ui.theme().is_dark());
    let layout = skin::layout();
    ui.row()
        .w_fill()
        .px(layout.medium)
        .py(layout.small)
        .gap(layout.small)
        .rounded(16.0)
        .bg(colors.danger_surface)
        .border(1, colors.error.alpha(0.3))
        .children(|ui| {
            ui.icon(IconName::Alert)
                .size(15)
                .text_color(colors.danger_text)
                .passive();
            ui.text(error)
                .text_size(13.0)
                .text_color(colors.danger_text)
                .w_fill()
                .selectable();
        });
}

/// Top-of-chat error notice matching React `ErrorBanner.tsx` & `ErrorBanner.module.css`.
pub fn chat_error_banner(ui: &mut Ui<'_>, error: &str, fatal: bool) -> (bool, bool) {
    let colors = skin::palette(ui.theme().is_dark());
    let layout = skin::layout();
    let (mut dismiss, mut reconnect) = (false, false);
    ui.row()
        .w_fill()
        .p(layout.gutter)
        .gap(layout.medium)
        .items_start()
        .rounded(16.0)
        .bg(colors.danger_surface)
        .border(1, colors.danger_surface)
        .children(|ui| {
            ui.row().pt(2.0).children(|ui| {
                ui.icon(IconName::Alert)
                    .size(16)
                    .text_color(colors.danger_text)
                    .passive();
            });
            ui.text(error)
                .text_size(14.0)
                .font_medium()
                .text_color(colors.danger_text)
                .w_fill()
                .selectable();
            if fatal {
                let (_, btn) = ui
                    .row()
                    .h(22.0)
                    .px(layout.small)
                    .gap(layout.tiny)
                    .items_center()
                    .rounded(layout.item_radius)
                    .bg(colors.surface)
                    .border(1, colors.danger_text.alpha(0.3))
                    .hover(|s| s.bg(colors.hover))
                    .children_with_response(|ui| {
                        ui.icon(IconName::Refresh)
                            .size(13)
                            .text_color(colors.danger_text)
                            .passive();
                        ui.text("重新连接")
                            .text_size(13.0)
                            .text_color(colors.danger_text);
                    });
                if btn.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                reconnect = btn.clicked();
            }
            let (_, close) = ui
                .row()
                .size(22.0, 22.0)
                .center()
                .rounded(layout.item_radius)
                .hover(|s| s.bg(colors.danger_text.alpha(0.12)))
                .children_with_response(|ui| {
                    ui.icon(IconName::Close)
                        .size(14)
                        .text_color(colors.danger_text)
                        .passive();
                });
            if close.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            dismiss = close.clicked();
        });
    (dismiss, reconnect)
}
