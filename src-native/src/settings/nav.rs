use cpui::{CursorIcon, Ui};

use super::{
    metadata::{GROUPS, Item},
    section::Section,
};
use crate::{
    sidebar_icons::{actions, settings},
    skin,
    skin_tokens::px,
    window_chrome,
};

pub(super) enum NavAction {
    Back,
    Select(Section),
}

pub(super) fn sidebar(ui: &mut Ui<'_>, query: &mut String, current: Section) -> Option<NavAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.column()
        .w(layout.settings_sidebar)
        .h_fill()
        .children(|ui| {
            window_chrome::drag_titlebar(ui, layout.titlebar, |ui| {
                if cfg!(not(target_os = "macos")) {
                    ui.row()
                        .fill()
                        .px(layout.gutter)
                        .items_center()
                        .children(|ui| {
                            ui.text("Piazza")
                                .text_size(px("fs-nav"))
                                .font_medium()
                                .text_color(colors.sidebar_text);
                        });
                }
            });
            navigation(ui, query, current)
        })
}

fn navigation(ui: &mut Ui<'_>, query: &mut String, current: Section) -> Option<NavAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut action = None;
    ui.scroll()
        .fill()
        .px(layout.small)
        .pb(layout.gutter)
        .children(|ui| {
            let (_, back) = ui
                .row()
                .w_fill()
                .h(32.0)
                .px(layout.small)
                .gap(layout.small)
                .items_center()
                .rounded(layout.item_radius)
                .as_button("返回应用", None)
                .hover(|style| style.bg(colors.hover))
                .children_with_response(|ui| {
                    settings::BACK.show(ui, colors.primary);
                    ui.text("返回应用")
                        .text_size(px("fs-nav"))
                        .text_color(colors.primary);
                });
            if back.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if back.clicked() {
                action = Some(NavAction::Back);
            }
            search(ui, query);
            let query = query.trim().to_lowercase();
            for (title, items) in GROUPS {
                if items.iter().any(|item| item.matches(&query)) {
                    ui.column().w_fill().pb(px("sp-5")).children(|ui| {
                        ui.row().px(layout.small).pb(layout.small).children(|ui| {
                            ui.text(title)
                                .text_size(px("fs-group"))
                                .text_color(colors.secondary);
                        });
                        for item in items.iter().filter(|item| item.matches(&query)) {
                            if entry(ui, item, item.section == current) {
                                action = Some(NavAction::Select(item.section));
                            }
                        }
                    });
                }
            }
        });
    action
}

fn search(ui: &mut Ui<'_>, query: &mut String) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.column()
        .w_fill()
        .px(layout.tiny)
        .pt(layout.medium)
        .pb(layout.gutter)
        .children(|ui| {
            ui.row()
                .w_fill()
                .h(30.0)
                .px(layout.small)
                .gap(layout.small)
                .items_center()
                .rounded(layout.item_radius)
                .bg(colors.hover)
                .children(|ui| {
                    actions::SEARCH.show(ui, colors.secondary);
                    ui.text_input(query)
                        .placeholder("搜索设置…")
                        .small()
                        .w_fill()
                        .bare();
                });
        });
}

fn entry(ui: &mut Ui<'_>, item: &Item, active: bool) -> bool {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let bg = if active {
        colors.selected
    } else {
        colors.hover
    };
    let fg = if active {
        colors.primary
    } else {
        colors.sidebar_text
    };
    let (_, response) = ui
        .row()
        .w_fill()
        .h(34.0)
        .px(layout.small)
        .gap(layout.small)
        .items_center()
        .rounded(layout.item_radius)
        .as_button(item.label, None)
        .when(active, |row| row.bg(bg))
        .hover(|style| style.bg(bg))
        .children_with_response(|ui| {
            item.icon.show(ui, fg);
            ui.text(item.label)
                .text_size(px("fs-nav"))
                .text_color(fg)
                .truncate();
        });
    if response.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    response.clicked()
}
