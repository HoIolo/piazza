use cpui::{CursorIcon, IconName, Ui};

use crate::{
    sidebar_menus, sidebar_state::SidebarState, sidebar_title, sidebar_tree::TreeAction, skin,
};

#[allow(clippy::too_many_arguments)]
pub fn session_row(
    state: &mut SidebarState,
    ui: &mut Ui<'_>,
    cwd: &str,
    path: &str,
    title: &str,
    selected: bool,
    pinned: bool,
    running: bool,
    waiting_input: bool,
) -> Option<TreeAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let key = format!("sess:{path}");
    let show_hover = state.is_active_row(&key);
    let menu_open = state.open_menu.as_deref() == Some(key.as_str());
    let highlighted = selected || show_hover || menu_open;
    let row_bg = if highlighted {
        colors.sidebar.mix(
            colors.sidebar_highlight.alpha(1.0),
            colors.sidebar_highlight.a,
        )
    } else {
        colors.sidebar
    };
    let mut pin_clicked = false;
    let mut more_resp = None;
    let (_, row) = ui
        .row()
        .w_fill()
        .h(layout.nav_row)
        .pl(layout.small)
        .pr(if show_hover {
            layout.tiny
        } else {
            layout.small
        })
        .gap(layout.small)
        .rounded(layout.row_radius)
        .when(selected || menu_open, |c| c.bg(colors.sidebar_highlight))
        .hover(|s| s.bg(colors.sidebar_highlight))
        .children_with_response(|ui| {
            if pinned {
                ui.icon(IconName::Pin)
                    .size(14)
                    .text_color(colors.tertiary)
                    .passive();
            }
            sidebar_title::session_title(&mut state.marquee, ui, &key, title, show_hover, row_bg);
            if show_hover {
                ui.row().gap(2.0).items_center().children(|ui| {
                    if sidebar_menus::icon_action(ui, IconName::Pin, 14.0).clicked() {
                        pin_clicked = true;
                    }
                    more_resp = Some(sidebar_menus::more_action(ui, menu_open));
                });
            } else if waiting_input {
                ui.icon(IconName::Help)
                    .size(14)
                    .text_color(colors.badge_input_text)
                    .passive();
            } else if running {
                ui.spinner();
            }
        });
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
        state.next_hovered = Some(key.clone());
    }
    let mut action = None;
    if let Some(trigger) = &more_resp {
        action = sidebar_menus::session_menu(state, ui, trigger, &key, path, pinned);
    }
    if action.is_none() {
        if pin_clicked {
            action = Some(TreeAction::PinSession(path.to_owned()));
        } else if row.clicked() && !more_resp.as_ref().is_some_and(cpui::Response::clicked) {
            action = Some(TreeAction::Switch(
                cwd.to_owned(),
                Some(path.to_owned()),
                title.to_owned(),
            ));
        }
    }
    action
}
