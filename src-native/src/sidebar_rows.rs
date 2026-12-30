use crate::sidebar_icons as icons;
use cpui::{CursorIcon, Ui};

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
    running: bool,
) -> Option<TreeAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let key = format!("proj:{cwd}");
    let show_hover = state.is_active_row(&key);
    let menu_open = state.open_menu.as_deref() == Some(key.as_str());
    let mut new_clicked = false;
    let mut control_pressed = false;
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
        .when(menu_open, |c| c.bg(colors.sidebar_highlight))
        .hover(|s| s.bg(colors.sidebar_highlight))
        .children_with_response(|ui| {
            ui.row().w(16.0).h(20.0).center().children(|ui| {
                let (glyph, color) = match (show_hover, collapsed) {
                    (true, true) => (icons::RIGHT, colors.sidebar_muted),
                    (true, false) => (icons::DOWN, colors.sidebar_muted),
                    (false, true) => (icons::FOLDER, colors.sidebar_text),
                    (false, false) => (icons::OPEN_FOLDER, colors.sidebar_text),
                };
                glyph.show(ui, color);
            });
            ui.text(name)
                .text_size(14.0)
                .text_color(colors.sidebar_text)
                .truncate()
                .w_fill();
            let opacity = ui.animate(("project-ring", cwd), f32::from(collapsed && running));
            if opacity > 0.0 {
                ui.row()
                    .opacity(opacity)
                    .children(crate::sidebar_session_row::running_ring);
            }
            if show_hover {
                ui.row().gap(layout.tiny).items_center().children(|ui| {
                    more_resp = Some(sidebar_menus::more_action(ui, menu_open));
                    let compose = sidebar_menus::compose_action(ui);
                    control_pressed = compose.pressed();
                    new_clicked = compose.clicked();
                });
            }
        });
    if !menu_open && !control_pressed && !more_resp.as_ref().is_some_and(cpui::Response::pressed) {
        state.drag.press(ui, &row, None, cwd, name, pinned);
    }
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
    let save = matches!(
        action,
        TreeAction::Move(_) | TreeAction::PinProject(_) | TreeAction::PinSession(_)
    );
    match action {
        TreeAction::Move(change) => {
            if !change.apply(&mut app.sidebar, &app.projects.groups) {
                return;
            }
        }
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
        TreeAction::RenameSession(path, title) => {
            app.sidebar.renaming_session = Some((path, title, None));
            ui.open_dialog("rename-session");
        }
        TreeAction::DeleteSession(path) => {
            app.bg_chats.stop_matching(&path);
            app.panel.forget_session(&path);
            let is_current = app
                .chat
                .session_file
                .as_deref()
                .is_some_and(|p| crate::chat::same_path(p, &path))
                || app
                    .selected
                    .as_deref()
                    .is_some_and(|p| crate::chat::same_path(p, &path));
            if is_current {
                app.discard_and_fresh_session(ui);
            }
            if let Err(error) = sessions::trash(&path) {
                app.chat.error = Some(format!("删除对话失败：{error}"));
                return;
            }
            app.projects.refresh(&ui.waker());
        }
    }
    if save {
        if let Err(error) = app.sidebar.order.save() {
            app.projects.error = Some(format!("保存侧栏排序失败：{error}"));
        }
        ui.request_repaint();
    }
}

pub fn render_rename_dialog(app: &mut Piazza, ui: &mut Ui<'_>) {
    let Some((path, mut draft, mut error)) = app.sidebar.renaming_session.take() else {
        return;
    };
    let mut submit = false;
    let mut close = false;
    ui.dialog("rename-session")
        .title("重命名对话")
        .children(|ui| {
            crate::form_controls::field(ui, "新名称", None, |ui| {
                submit = crate::form_controls::text_input(ui, &mut draft)
                    .placeholder("输入新的对话标题")
                    .autofocus()
                    .show()
                    .submitted();
            });
            match crate::form_controls::footer(ui, error.as_deref(), "保存") {
                Some(false) => close = true,
                Some(true) => submit = true,
                None => {}
            }
        });
    if submit {
        let name = draft.replace(['\r', '\n'], " ");
        let name = name.trim().to_owned();
        if name.is_empty() {
            error = Some("会话名称不能为空".into());
        } else {
            match commit_session_rename(app, ui, &path, &name) {
                Ok(()) => close = true,
                Err(err) => error = Some(err),
            }
        }
    }
    if close {
        ui.close_dialog("rename-session");
    }
    if ui.is_dialog_open("rename-session") {
        app.sidebar.renaming_session = Some((path, draft, error));
    }
}

fn commit_session_rename(
    app: &mut Piazza,
    ui: &Ui<'_>,
    path: &str,
    name: &str,
) -> Result<(), String> {
    let is_current = app
        .chat
        .session_file
        .as_deref()
        .is_some_and(|p| crate::chat::same_path(p, path))
        || app
            .selected
            .as_deref()
            .is_some_and(|p| crate::chat::same_path(p, path));
    if is_current
        && app.chat.connected
        && app.chat.send_command(serde_json::json!({
            "type": "set_session_name",
            "id": "rename",
            "name": name,
        }))
    {
        app.chat.session_name = Some(name.to_owned());
        app.title = name.to_owned();
    } else if !app.bg_chats.rename_matching(path, name) {
        let saved = sessions::rename(path, name)?;
        if is_current {
            app.chat.session_name = Some(saved.clone());
            app.title = saved;
        }
    }
    app.projects.update_session_title(path, name);
    app.projects.refresh(&ui.waker());
    Ok(())
}
