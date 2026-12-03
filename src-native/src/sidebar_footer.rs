use cpui::{Align, CursorIcon, IconName, Side, Ui};

use crate::{
    app::Piazza,
    sidebar_menus::{menu_item, menu_sep},
    skin,
};

const README_URL: &str = "https://github.com/HoIolo/piazza#readme";
const RELEASES_URL: &str = "https://github.com/HoIolo/piazza/releases";

pub fn footer(app: &mut Piazza, ui: &mut Ui<'_>) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let menu_open = app.sidebar.open_menu.as_deref() == Some("footer:menu");
    let help_hovered = app.sidebar.is_active_row("footer:help");
    let shortcut = if cfg!(target_os = "macos") {
        "⌘,"
    } else {
        "Ctrl+,"
    };
    let mut open_settings = false;
    let mut popover_open = false;
    let mut help_clicked = false;
    ui.row()
        .w_fill()
        .h(48.0)
        .px(layout.small)
        .gap(layout.small)
        .items_center()
        .children(|ui| {
            let (_, trigger) = ui
                .row()
                .w_fill()
                .h(32.0)
                .px(layout.small)
                .gap(layout.small)
                .rounded(layout.row_radius)
                .when(menu_open, |c| c.bg(colors.selected))
                .hover(|s| {
                    s.bg(if menu_open {
                        colors.selected
                    } else {
                        colors.sidebar_hover
                    })
                })
                .children_with_response(|ui| {
                    ui.icon(IconName::Gear)
                        .size(18)
                        .text_color(colors.primary)
                        .passive();
                    ui.text("Piazza")
                        .text_size(14.0)
                        .text_color(colors.primary)
                        .truncate()
                        .w_fill();
                });
            if trigger.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            ui.popover(&trigger)
                .side(Side::Top)
                .align(Align::Start)
                .w(220.0)
                .menu_panel(
                    colors.popover_bg,
                    colors.popover_border,
                    layout.palette_radius,
                    colors.popover_shadow,
                )
                .children(|ui| {
                    popover_open = true;
                    ui.row().px(layout.medium).py(layout.small).children(|ui| {
                        ui.text("Piazza").text_size(14.0).text_color(colors.primary);
                    });
                    menu_sep(ui);
                    if menu_item(ui, IconName::Gear, "设置", Some(shortcut), false).clicked() {
                        ui.close_popover();
                        open_settings = true;
                    }
                    if menu_item(ui, IconName::Refresh, "检查更新", None, false).clicked() {
                        ui.close_popover();
                        let _ = open::that_detached(RELEASES_URL);
                    }
                    if menu_item(ui, IconName::ExternalLink, "GitHub README", None, false).clicked()
                    {
                        ui.close_popover();
                        let _ = open::that_detached(README_URL);
                    }
                });
            if popover_open {
                app.sidebar.next_open_menu = Some("footer:menu".into());
            }
            let help_fg = if help_hovered {
                colors.primary
            } else {
                colors.secondary
            };
            let (_, help) = ui
                .row()
                .w(24.0)
                .h(24.0)
                .center()
                .rounded(layout.tree_radius)
                .hover(|s| s.bg(colors.sidebar_hover))
                .children_with_response(|ui| {
                    ui.icon(IconName::Help)
                        .size(16)
                        .text_color(help_fg)
                        .passive();
                });
            if help.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
                app.sidebar.next_hovered = Some("footer:help".into());
            }
            help_clicked = help.clicked();
        });
    if help_clicked {
        let _ = open::that_detached(README_URL);
    }
    if open_settings {
        app.settings.open_default();
    }
}
