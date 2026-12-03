use cpui::{CursorIcon, IconName, Ui};

pub use crate::sidebar_session_row::session_row;
use crate::{
    app::Piazza, sessions, sidebar_menus, sidebar_state::SidebarState, sidebar_tree::TreeAction,
    skin,
};

pub fn project_row(
    state: &mut SidebarState,
    ui: &mut Ui<'_>,
    cwd: &str,
    name: &str,
    collapsed: bool,
    pinned: bool,
) -> Option<TreeAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let key = format!("proj:{cwd}");
    let show_hover = state.is_active_row(&key);
    let menu_open = state.open_menu.as_deref() == Some(key.as_str());
    let mut new_clicked = false;
    let mut more_resp = None;
    let (_, row) = ui
        .row()
        .w_fill()
        .h(layout.nav_row)
        .pl(layout.small)
        .pr(layout.tiny)
        .gap(layout.small)
        .rounded(layout.row_radius)
        .when(menu_open, |c| c.bg(colors.sidebar_highlight))
        .hover(|s| s.bg(colors.sidebar_highlight))
        .children_with_response(|ui| {
            ui.row().w(16.0).h(20.0).center().children(|ui| {
                if show_hover {
                    let ch = if collapsed {
                        IconName::ChevronRight
                    } else {
                        IconName::ChevronDown
                    };
                    ui.icon(ch)
                        .size(14)
                        .text_color(colors.sidebar_muted)
                        .passive();
                } else {
                    let folder = if collapsed {
                        IconName::Folder
                    } else {
                        IconName::FolderOpen
                    };
                    ui.icon(folder)
                        .size(16)
                        .text_color(colors.sidebar_text)
                        .passive();
                }
            });
            ui.text(name)
                .text_size(14.0)
                .text_color(colors.sidebar_text)
                .truncate()
                .w_fill();
            if show_hover {
                ui.row().gap(layout.tiny).items_center().children(|ui| {
                    more_resp = Some(sidebar_menus::more_action(ui, menu_open));
                    if sidebar_menus::compose_action(ui).clicked() {
                        new_clicked = true;
                    }
                });
            }
        });
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
        state.next_hovered = Some(key.clone());
    }
    let mut action = None;
    if let Some(trigger) = &more_resp {
        action = sidebar_menus::project_menu(state, ui, trigger, &key, cwd, pinned);
    }
    if action.is_none() {
        if new_clicked {
            action = Some(TreeAction::Switch(cwd.to_owned(), None, String::new()));
        } else if row.clicked() && !more_resp.as_ref().is_some_and(cpui::Response::clicked) {
            action = Some(TreeAction::ToggleCollapse(cwd.to_owned()));
        }
    }
    action
}

pub fn apply_tree_action(app: &mut Piazza, ui: &mut Ui<'_>, action: TreeAction) {
    match action {
        TreeAction::Switch(cwd, session, title) => {
            app.workbench.open = false;
            app.switch_to(cwd, session, title, &ui.waker());
        }
        TreeAction::ToggleCollapse(cwd) => app.sidebar.toggle_project(&cwd),
        TreeAction::ToggleMore(cwd, total) => app.sidebar.toggle_more(&cwd, total),
        TreeAction::PinProject(cwd) => app.sidebar.toggle_pin_project(&cwd),
        TreeAction::HideProject(cwd) => {
            app.sidebar.hidden_projects.insert(cwd);
        }
        TreeAction::PinSession(path) => app.sidebar.toggle_pin_session(&path),
        TreeAction::DeleteSession(path) => {
            if let Err(error) = sessions::trash(&path) {
                app.chat.error = Some(format!("删除对话失败：{error}"));
                return;
            }
            if app.chat.session_file.as_deref() == Some(path.as_str())
                || app.selected.as_deref() == Some(path.as_str())
            {
                app.fresh_session(ui);
            }
            app.projects.refresh(&ui.waker());
        }
    }
}
