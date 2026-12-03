use cpui::Ui;

use crate::{app::Piazza, sidebar_rows, sidebar_tree_parts, skin};

pub enum TreeAction {
    Switch(String, Option<String>, String),
    ToggleCollapse(String),
    ToggleMore(String, usize),
    PinProject(String),
    HideProject(String),
    PinSession(String),
    DeleteSession(String),
}

pub fn render(app: &mut Piazza, ui: &mut Ui<'_>) -> Option<TreeAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let busy = app.chat.busy();
    let has_request = !app.chat.requests.is_empty();
    let mut action = None;
    let mut add_project = false;
    let mut retry_projects = false;

    let mut order: Vec<usize> = (0..app.projects.groups.len())
        .filter(|&i| {
            !app.sidebar
                .hidden_projects
                .contains(&app.projects.groups[i].cwd)
        })
        .collect();
    order.sort_by_key(|&i| {
        !app.sidebar
            .pinned_projects
            .contains(&app.projects.groups[i].cwd)
    });

    ui.scroll()
        .fill()
        .pl(layout.small)
        .pr(layout.tiny)
        .pb(layout.gutter)
        .gap(0.0)
        .children(|ui| {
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
                let group = &app.projects.groups[idx];
                let collapsed = app.sidebar.collapsed.contains(&group.cwd);
                let pinned = app.sidebar.pinned_projects.contains(&group.cwd);
                ui.key(&group.cwd, |ui| {
                    ui.column()
                        .w_fill()
                        .pb(if collapsed { 0.0 } else { layout.small })
                        .children(|ui| {
                            if let Some(a) = sidebar_rows::project_row(
                                &mut app.sidebar,
                                ui,
                                &group.cwd,
                                &group.name,
                                collapsed,
                                pinned,
                            ) {
                                action = Some(a);
                            }
                            if !collapsed && !group.sessions.is_empty() {
                                let mut items: Vec<_> = group.sessions.iter().collect();
                                items.sort_by_key(|s| {
                                    !app.sidebar.pinned_sessions.contains(&s.path)
                                });
                                let total = items.len();
                                let limit = app.sidebar.visible_limit(&group.cwd);
                                ui.column()
                                    .pl(layout.nav_indent - layout.small)
                                    .pt(1.0)
                                    .gap(1.0)
                                    .w_fill()
                                    .children(|ui| {
                                        for session in items.into_iter().take(limit) {
                                            ui.key(&session.path, |ui| {
                                                let selected = !app.workbench.open
                                                    && app
                                                        .chat
                                                        .matches(&group.cwd, Some(&session.path));
                                                let s_pin = app
                                                    .sidebar
                                                    .pinned_sessions
                                                    .contains(&session.path);
                                                if let Some(a) = sidebar_rows::session_row(
                                                    &mut app.sidebar,
                                                    ui,
                                                    &group.cwd,
                                                    &session.path,
                                                    &session.title,
                                                    selected,
                                                    s_pin,
                                                    selected && busy,
                                                    selected && has_request,
                                                ) {
                                                    action = Some(a);
                                                }
                                            });
                                        }
                                        if total > crate::sidebar_state::PAGE_SIZE {
                                            let label = if total > limit {
                                                "展开显示"
                                            } else {
                                                "收起"
                                            };
                                            if sidebar_tree_parts::more_button(
                                                &mut app.sidebar,
                                                ui,
                                                &group.cwd,
                                                label,
                                            ) {
                                                action = Some(TreeAction::ToggleMore(
                                                    group.cwd.clone(),
                                                    total,
                                                ));
                                            }
                                        }
                                    });
                            }
                        });
                });
            }
            if let Some(error) = &app.projects.error {
                ui.text(error).text_sm().text_color(colors.tertiary);
                retry_projects = ui.button("重新读取项目").ghost().small().clicked();
            }
        });
    if add_project && !busy {
        app.choose_project(ui);
    }
    if retry_projects {
        app.projects.refresh(&ui.waker());
    }
    action
}
