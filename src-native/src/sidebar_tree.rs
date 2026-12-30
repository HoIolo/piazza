use cpui::Ui;

use crate::{app::Piazza, sidebar_rows, sidebar_tree_parts, skin};

pub(crate) mod drag;
mod feedback;
pub(crate) mod order;
#[cfg(test)]
mod tests;

pub enum TreeAction {
    Move(drag::Move),
    Switch(String, Option<String>, String),
    ToggleCollapse(String),
    ToggleMore(String, usize),
    PinProject(String),
    HideProject(String),
    PinSession(String),
    RenameSession(String, String),
    DeleteSession(String),
}

pub fn render(app: &mut Piazza, ui: &mut Ui<'_>) -> Option<TreeAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut action = None;
    let mut add_project = false;
    let mut retry_projects = false;

    app.sidebar.drag.begin(ui);
    let order = app
        .sidebar
        .order
        .projects(&app.projects.groups, &app.sidebar.hidden_projects);

    let (_, scroll) = ui
        .scroll()
        .fill()
        .pl(layout.small)
        .pr(layout.tiny)
        .pb(layout.gutter)
        .gap(0.0)
        .children_with_response(|ui| {
            add_project = sidebar_tree_parts::group_header(&mut app.sidebar, ui);
            if !app.sidebar.projects_open {
                return;
            }
            if order.is_empty() && app.projects.loading() {
                sidebar_tree_parts::skeleton(ui);
                return;
            }
            if order.is_empty() && app.projects.error.is_none() {
                ui.row().p(layout.small).children(|ui| {
                    ui.text("还没有项目，点右上角 + 选一个目录")
                        .text_size(14.0)
                        .text_color(colors.sidebar_muted);
                });
            }
            for idx in order {
                let key = app.projects.groups[idx].cwd.clone();
                action = ui.key(&key, |ui| project(app, ui, idx)).or(action.take());
            }
            if let Some(error) = &app.projects.error {
                ui.text(error).text_sm().text_color(colors.tertiary);
                retry_projects = ui.button("重新读取项目").ghost().small().clicked();
            }
        });
    if add_project {
        app.choose_project(ui);
    }
    if retry_projects {
        app.projects.refresh(&ui.waker());
    }
    app.sidebar.drag.finish(ui, &scroll, action)
}

fn project(app: &mut Piazza, ui: &mut Ui<'_>, idx: usize) -> Option<TreeAction> {
    let layout = skin::layout();
    let mut action = None;
    let key = &app.projects.groups[idx].cwd;
    let pinned = app.sidebar.order.pinned_projects.contains(key);
    let opacity = app.sidebar.drag.opacity(ui, key, true);
    let column = ui.column().w_fill().gap(0.0).opacity(opacity);
    let (_, block) = column.children_with_response(|ui| {
        let group = &app.projects.groups[idx];
        let cwd = &group.cwd;
        let collapsed = app.sidebar.collapsed.contains(cwd);
        let running = collapsed
            && (app.bg_chats.project_running(&app.chat, cwd)
                || app.panel.project_running(&app.cwd, cwd));
        action = sidebar_rows::project_row(
            &mut app.sidebar,
            ui,
            cwd,
            &group.name,
            collapsed,
            pinned,
            running,
        );
        if group.sessions.is_empty() {
            return;
        }
        let fade = ui.animate("sessions-opacity", f32::from(!collapsed));
        ui.reveal_height("sessions", !collapsed, crate::chat_ui::motion::ease, |ui| {
            ui.column()
                .opacity(fade)
                .pb(layout.small)
                .pl(layout.nav_indent - layout.small)
                .pt(1.0)
                .gap(1.0)
                .w_fill()
                .children(|ui| {
                    action = sessions(app, ui, idx).or(action.take());
                });
        });
    });
    let cwd = &app.projects.groups[idx].cwd;
    app.sidebar.drag.target(None, cwd, pinned, block.rect());
    action
}

fn sessions(app: &mut Piazza, ui: &mut Ui<'_>, idx: usize) -> Option<TreeAction> {
    let group = &app.projects.groups[idx];
    let cwd = &group.cwd;
    let total = group.sessions.len();
    let limit = app.sidebar.visible_limit(cwd);
    let mut action = None;
    for session in app.sidebar.order.visible(group, limit) {
        ui.key(&session.path, |ui| {
            let current = app.chat.matches(cwd, Some(&session.path));
            let pinned = app.sidebar.order.pinned_sessions.contains(&session.path);
            let bg = app.bg_chats.status_for(cwd, &session.path);
            let side = if current {
                app.panel.active_status()
            } else {
                app.panel.parked_status_for(cwd, &session.path)
            };
            if let Some(next) = sidebar_rows::session_row(
                &mut app.sidebar,
                ui,
                cwd,
                &session.path,
                &session.title,
                current && !app.workbench.open,
                pinned,
                (current && (app.chat.busy() || app.chat.ui.compacting))
                    || bg.running
                    || side.running,
                (current && !app.chat.requests.is_empty())
                    || bg.waiting_input
                    || side.waiting_input,
            ) {
                action = Some(next);
            }
        });
    }
    if total > crate::sidebar_state::PAGE_SIZE {
        let label = if total > limit {
            "展开显示"
        } else {
            "收起"
        };
        if sidebar_tree_parts::more_button(&mut app.sidebar, ui, cwd, label) {
            action = Some(TreeAction::ToggleMore(cwd.clone(), total));
        }
    }
    action
}
