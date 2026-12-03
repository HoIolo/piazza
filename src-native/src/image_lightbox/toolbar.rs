use cpui::{CursorIcon, FileDialog, IconName, Place, Ui};

use super::zoom_menu::zoom_menu;
use crate::{skin, window_chrome};

pub(super) struct ToolbarAction {
    pub fit: bool,
    pub zoom_to: Option<f32>,
    pub close: bool,
    pub step: i32,
}

pub(super) fn render_chrome(
    ui: &mut Ui<'_>,
    index: usize,
    total: usize,
    actual_percent: f32,
    fit_scale: f32,
    alpha: f32,
    save_name: &str,
) -> ToolbarAction {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (win_w, win_h) = ui.window_size();
    let right_pad = window_chrome::controls_width() + layout.medium;
    let mut act = ToolbarAction {
        fit: false,
        zoom_to: None,
        close: false,
        step: 0,
    };
    ui.overlay(Place::Exact(0.0, 0.0))
        .opacity(alpha)
        .children(|ui| {
            ui.row()
                .w(win_w)
                .h(52.0)
                .pl(layout.gutter)
                .pr(right_pad)
                .items_center()
                .justify_between()
                .children(|ui| {
                    if total > 1 {
                        ui.row()
                            .px(layout.medium)
                            .py(4.0)
                            .rounded(999.0)
                            .bg(colors.popover_bg)
                            .border(1, colors.popover_border)
                            .shadow(14, 4, colors.popover_shadow)
                            .children(|ui| {
                                ui.text(format!("{} / {total}", index + 1))
                                    .text_size(13.0)
                                    .font_medium()
                                    .text_color(colors.secondary);
                            });
                    } else {
                        ui.row().w(1.0).children(|_| {});
                    }
                    ui.row()
                        .p(3.0)
                        .gap(layout.tiny)
                        .items_center()
                        .rounded(999.0)
                        .bg(colors.popover_bg)
                        .border(1, colors.popover_border)
                        .shadow(14, 4, colors.popover_shadow)
                        .children(|ui| {
                            let (fit, zoom_to) = zoom_menu(ui, actual_percent, fit_scale);
                            (act.fit, act.zoom_to) = (fit, zoom_to);
                            if icon_btn(ui, IconName::Download, 16.0) {
                                ui.show_file_dialog(
                                    "lightbox-save",
                                    FileDialog::save_file().file_name(save_name),
                                );
                            }
                            if icon_btn(ui, IconName::Close, 17.0) {
                                act.close = true;
                            }
                        });
                });
        });
    let nav_y = (win_h - 36.0) * 0.5;
    if total > 1 && index > 0 && nav_btn(ui, layout.gutter, nav_y, IconName::ChevronLeft, alpha) {
        act.step = -1;
    }
    if total > 1
        && index + 1 < total
        && nav_btn(
            ui,
            win_w - layout.gutter - 36.0,
            nav_y,
            IconName::ChevronRight,
            alpha,
        )
    {
        act.step = 1;
    }
    act
}

fn icon_btn(ui: &mut Ui<'_>, icon: IconName, size: f32) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, btn) = ui
        .row()
        .size(30.0, 30.0)
        .center()
        .rounded(999.0)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(icon)
                .size(size)
                .text_color(colors.secondary)
                .passive();
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    btn.clicked()
}

fn nav_btn(ui: &mut Ui<'_>, x: f32, y: f32, icon: IconName, alpha: f32) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, btn) = ui
        .overlay(Place::Exact(x, y))
        .size(36.0, 36.0)
        .center()
        .rounded(999.0)
        .opacity(alpha)
        .bg(colors.popover_bg)
        .border(1, colors.popover_border)
        .shadow(14, 4, colors.popover_shadow)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(icon)
                .size(20)
                .text_color(colors.secondary)
                .passive();
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    btn.clicked()
}
