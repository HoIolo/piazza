use cpui::{Color, CursorIcon, IconName, Ui};

use super::{ComputerUse, model::ControlledWindow};
use crate::{skin, skin_tokens::color};

pub fn render_toolbar(
    ui: &mut Ui<'_>,
    count: usize,
    expanded: bool,
    toggle_expand: &mut bool,
    close_preview: &mut bool,
) -> (bool, bool) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (_, bar) = ui
        .row()
        .w_fill()
        .py(6.0)
        .pl(layout.medium)
        .pr(layout.small)
        .gap(layout.small)
        .items_center()
        .rounded(999.0)
        .bg(colors.popover_bg)
        .border(1, colors.border_strong)
        .shadow(16, 6, colors.popover_shadow)
        .children_with_response(|ui| {
            ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                ui.icon(IconName::Monitor)
                    .size(14)
                    .text_color(colors.primary)
                    .passive();
                ui.text("操作预览")
                    .text_size(12.0)
                    .font_medium()
                    .text_color(colors.primary);
                if count > 1 {
                    ui.row()
                        .px(6.0)
                        .py(1.0)
                        .rounded(999.0)
                        .bg(colors.bubble)
                        .children(|ui| {
                            ui.text(format!("{count} 个窗口"))
                                .text_size(11.0)
                                .text_color(colors.secondary);
                        });
                }
            });
            ui.row().gap(2.0).items_center().children(|ui| {
                let icon = if expanded {
                    IconName::ChevronUp
                } else {
                    IconName::Layers
                };
                if count > 1 && icon_btn(ui, icon, colors.secondary, colors.hover) {
                    *toggle_expand = true;
                }
                if icon_btn(ui, IconName::Close, colors.secondary, colors.hover) {
                    *close_preview = true;
                }
            });
        });
    (bar.pressed(), bar.double_clicked())
}

pub fn card_footer(ui: &mut Ui<'_>, win: &ControlledWindow) {
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    ui.row()
        .w_fill()
        .h(30.0)
        .px(layout.medium)
        .gap(layout.small)
        .items_center()
        .children(|ui| {
            let label = if win.last_action.is_empty() {
                "已连接"
            } else {
                &win.last_action
            };
            ui.text(label)
                .text_size(11.0)
                .text_color(colors.secondary)
                .truncate()
                .w_fill();
            let (bg, fg, tag) = if win.active {
                (
                    color("badge-input-bg", dark),
                    colors.badge_input_text,
                    "控制中",
                )
            } else {
                (colors.bubble, colors.tertiary, "已连接")
            };
            ui.row()
                .px(6.0)
                .py(1.0)
                .rounded(999.0)
                .bg(bg)
                .children(|ui| {
                    ui.text(tag).text_size(10.0).font_medium().text_color(fg);
                });
        });
}

pub fn icon_btn(ui: &mut Ui<'_>, icon: IconName, fg: Color, hover: Color) -> bool {
    let (_, resp) = ui
        .row()
        .size(22.0, 22.0)
        .center()
        .rounded(6.0)
        .hover(|s| s.bg(hover))
        .children_with_response(|ui| {
            ui.icon(icon).size(13).text_color(fg).passive();
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

pub fn update_drag(
    cu: &mut ComputerUse,
    ui: &Ui<'_>,
    (pressed, dbl): (bool, bool),
    pos: (f32, f32),
    (win_w, win_h): (f32, f32),
    width: f32,
) {
    if dbl {
        (cu.position, cu.dragging) = (None, false);
    } else if pressed && let Some(ptr) = ui.input().pointer {
        (cu.dragging, cu.drag_origin, cu.drag_start_pos) = (true, ptr, pos);
    }
    if cu.dragging {
        if ui.input().down {
            if let Some(ptr) = ui.input().pointer {
                let nx = (cu.drag_start_pos.0 + ptr.0 - cu.drag_origin.0)
                    .clamp(8.0, (win_w - width - 8.0).max(8.0));
                let ny = (cu.drag_start_pos.1 + ptr.1 - cu.drag_origin.1)
                    .clamp(8.0, (win_h - 120.0).max(8.0));
                cu.position = Some((nx, ny));
            }
        } else {
            cu.dragging = false;
        }
    }
}
