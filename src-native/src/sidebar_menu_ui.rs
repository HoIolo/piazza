use cpui::{Color, CursorIcon, IconName, Rect, Sizing, Ui};

use crate::{codex_icons, skin};

pub fn action_btn(
    ui: &mut Ui<'_>,
    active: bool,
    body: impl FnOnce(&mut Ui<'_>, Color),
) -> cpui::Response {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .w(24.0)
        .h(24.0)
        .center()
        .rounded(6.0)
        .when(active, |c| c.bg(colors.selected))
        .hover(|s| s.bg(colors.selected))
        .children_with_response(|ui| {
            let fg = if active {
                colors.primary
            } else {
                colors.secondary
            };
            body(ui, fg);
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp
}

pub fn compose_action(ui: &mut Ui<'_>) -> cpui::Response {
    action_btn(ui, false, |ui, fg| codex_icons::compose(ui, 16.0, fg))
}

pub fn more_action(ui: &mut Ui<'_>, open: bool) -> cpui::Response {
    action_btn(ui, open, |ui, fg| codex_icons::more(ui, 18.0, fg))
}

pub fn icon_action(ui: &mut Ui<'_>, icon: IconName, size: f32) -> cpui::Response {
    action_btn(ui, false, |ui, fg| {
        ui.icon(icon).size(size).text_color(fg).passive();
    })
}

pub fn menu_item(
    ui: &mut Ui<'_>,
    icon: IconName,
    label: &str,
    hint: Option<&str>,
    danger: bool,
) -> cpui::Response {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let fg = if danger { colors.error } else { colors.primary };
    let icon_fg = if danger {
        colors.error
    } else {
        colors.secondary
    };
    let (_, resp) = ui
        .row()
        .w_fill()
        .h(32.0)
        .px(layout.small)
        .gap(layout.small)
        .rounded(layout.row_radius)
        .items_center()
        .hover(|s| s.bg(colors.sidebar_hover))
        .children_with_response(|ui| {
            ui.icon(icon).size(16).text_color(icon_fg).passive();
            ui.text(label)
                .text_size(14.0)
                .text_color(fg)
                .truncate()
                .w_fill();
            if let Some(h) = hint {
                ui.text(h).text_size(13.0).text_color(colors.tertiary);
            }
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp
}

pub fn menu_sep(ui: &mut Ui<'_>) {
    let border = skin::palette(ui.theme().is_dark()).border;
    ui.row().w_fill().px(8.0).py(4.0).children(|ui| {
        ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
            p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), border);
        });
    });
}

pub fn group_label(ui: &mut Ui<'_>, text: &str) {
    let fg = skin::palette(ui.theme().is_dark()).tertiary;
    ui.row().w_fill().px(8.0).py(4.0).children(|ui| {
        ui.text(text).text_size(13.0).text_color(fg);
    });
}

pub fn check_row(
    ui: &mut Ui<'_>,
    icon: IconName,
    label: &str,
    hint: Option<&str>,
    selected: bool,
) -> cpui::Response {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (_, resp) = ui
        .row()
        .w_fill()
        .h(32.0)
        .px(layout.small)
        .gap(layout.small)
        .rounded(layout.row_radius)
        .items_center()
        .hover(|s| s.bg(colors.sidebar_hover))
        .children_with_response(|ui| {
            ui.icon(icon)
                .size(16)
                .text_color(colors.secondary)
                .passive();
            ui.text(label)
                .text_size(14.0)
                .text_color(colors.primary)
                .truncate()
                .w_fill();
            if let Some(h) = hint {
                ui.text(h).text_size(13.0).text_color(colors.tertiary);
            }
            if selected {
                ui.icon(IconName::Check)
                    .size(15)
                    .text_color(colors.primary)
                    .passive();
            }
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp
}
