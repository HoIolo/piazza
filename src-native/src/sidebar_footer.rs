use crate::sidebar_icons as icons;
use cpui::{Align, Color, CursorIcon, IconName, Rect, Side, Sizing, Ui};

use crate::{
    app::Piazza,
    chat_ui::motion,
    sidebar_menus::{menu_item, menu_sep},
    skin,
};

const README_URL: &str = "https://github.com/HoIolo/piazza#readme";

pub fn footer(app: &mut Piazza, ui: &mut Ui<'_>) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let badge = app.updater.sidebar_badge();
    let mut open_updater_modal = false;
    ui.reveal_height("sidebar-update-pill", badge.is_some(), motion::ease, |ui| {
        if let Some(badge) = &badge {
            open_updater_modal = render_update_pill(ui, badge, colors);
        }
    });
    if open_updater_modal {
        app.updater.open_modal();
    }

    let menu_open = app.sidebar.open_menu.as_deref() == Some("footer:menu");
    let help_hovered = app.sidebar.is_active_row("footer:help");
    let shortcut = if cfg!(target_os = "macos") {
        "⌘,"
    } else {
        "Ctrl+,"
    };
    let mut open_settings = false;
    let mut check_updates = false;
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
                    icons::SETTINGS.show(ui, colors.primary);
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
                        check_updates = true;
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
                    icons::HELP.show(ui, help_fg);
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
    if check_updates {
        app.updater.check_manual(&ui.waker(), true);
    }
}

fn render_update_pill(
    ui: &mut Ui<'_>,
    badge: &crate::updater::SidebarBadge,
    colors: skin::Palette,
) -> bool {
    let layout = skin::layout();
    let dark = ui.theme().is_dark();
    let accent = if badge.progress.is_some_and(|p| p >= 0.99) {
        colors.diff_add
    } else if badge.accent {
        colors.blue
    } else {
        colors.secondary
    };
    let warm = Color::hex(0xf48c37);
    let mut clicked = false;
    ui.row().w_fill().px(layout.small).pt(4.0).children(|ui| {
        let (_, resp) = ui
            .column()
            .w_fill()
            .px(10.0)
            .py(7.0)
            .gap(5.0)
            .rounded(10.0)
            .bg(accent.alpha(if dark { 0.14 } else { 0.09 }))
            .border(1, accent.alpha(if dark { 0.28 } else { 0.22 }))
            .as_button(&badge.label, None)
            .hover(|s| s.bg(accent.alpha(if dark { 0.20 } else { 0.14 })))
            .children_with_response(|ui| {
                ui.row().w_fill().gap(7.0).items_center().children(|ui| {
                    let dot = if badge.progress.is_none() { warm } else { accent };
                    ui.canvas(8.0, 8.0).passive().paint(move |p| {
                        p.rounded(Rect::new(0.0, 0.0, 8.0, 8.0), 4.0, dot.alpha(0.28));
                        p.rounded(Rect::new(1.5, 1.5, 5.0, 5.0), 2.5, dot);
                    });
                    ui.text(&badge.label)
                        .text_size(12.0)
                        .font_medium()
                        .text_color(colors.primary)
                        .truncate()
                        .w_fill();
                });
                if let Some(ratio) = badge.progress {
                    ui.canvas(Sizing::FILL, 3.0).passive().paint(move |p| {
                        let (w, h) = p.size();
                        p.rounded(Rect::new(0.0, 0.0, w, h), 1.5, accent.alpha(0.18));
                        let fw = (w * ratio.clamp(0.0, 1.0)).max(3.0).min(w);
                        p.rounded(Rect::new(0.0, 0.0, fw, h), 1.5, accent);
                    });
                }
            });
        if resp.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        clicked = resp.clicked();
    });
    clicked
}
