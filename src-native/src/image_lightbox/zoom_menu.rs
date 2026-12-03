use cpui::{Align, CursorIcon, IconName, Side, Ui};

use crate::skin;

const ZOOM_STEPS: [f32; 8] = [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0];

pub(super) fn zoom_menu(ui: &mut Ui<'_>, actual: f32, fit_scale: f32) -> (bool, Option<f32>) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let label = format!("{}%", (actual * 100.0).round() as i32);
    let (mut fit, mut zoom_to) = (false, None);
    let (_, trig) = ui
        .row()
        .h(30.0)
        .pl(layout.medium)
        .pr(layout.small)
        .gap(layout.tiny)
        .items_center()
        .rounded(999.0)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.text(&label)
                .text_size(13.0)
                .font_semibold()
                .text_color(colors.primary);
            ui.icon(IconName::ChevronDown)
                .size(13)
                .text_color(colors.tertiary)
                .passive();
        });
    if trig.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    ui.popover(&trig)
        .side(Side::Bottom)
        .align(Align::End)
        .children(|ui| {
            ui.column()
                .w(128.0)
                .p(4.0)
                .gap(2.0)
                .rounded(layout.card)
                .bg(colors.popover_bg)
                .border(1, colors.popover_border)
                .shadow(16, 4, colors.popover_shadow)
                .children(|ui| {
                    if menu_row(ui, "适配窗口", (actual - fit_scale).abs() < 0.005) {
                        fit = true;
                        ui.close_popover();
                    }
                    for step in ZOOM_STEPS {
                        let text = format!("{}%", (step * 100.0).round() as i32);
                        if menu_row(ui, &text, (step - actual).abs() < 0.005) {
                            zoom_to = Some(step / fit_scale.max(0.01));
                            ui.close_popover();
                        }
                    }
                });
        });
    (fit, zoom_to)
}

fn menu_row(ui: &mut Ui<'_>, label: &str, selected: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, row) = ui
        .row()
        .w_fill()
        .px(10.0)
        .py(6.0)
        .items_center()
        .justify_between()
        .rounded(6.0)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.text(label).text_size(13.0).text_color(colors.primary);
            if selected {
                ui.icon(IconName::Check)
                    .size(13)
                    .text_color(colors.primary)
                    .passive();
            }
        });
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    row.clicked()
}
