use crate::sidebar_icons as icons;
use cpui::{Shortcut, Ui};

use crate::{
    app::Piazza, session_search, sidebar_agent, sidebar_chrome, sidebar_footer, sidebar_rows,
    sidebar_tree, skin, workbench::WorkbenchTab,
};

pub fn ui(app: &mut Piazza, ui: &mut Ui<'_>) {
    if ui.shortcut_pressed(Shortcut::command('b')) {
        app.sidebar.toggle();
    }
    if ui.shortcut_pressed(Shortcut::command(',')) {
        app.settings.open_default();
    }
    if ui.shortcut_pressed(Shortcut::command('n')) {
        start_new_conversation(app, ui);
    }
    if ui.shortcut_pressed(Shortcut::command('k')) {
        ui.open_dialog("sessions-search");
    }
    if ui.shortcut_pressed(Shortcut::command('o')) {
        app.choose_project(ui);
    }
    if app.sidebar.width < 1.0 {
        sidebar_rows::render_rename_dialog(app, ui);
        session_search::ui(app, ui);
        return;
    }
    let colors = skin::palette(ui.theme().is_dark());
    let bg = colors.sidebar;
    app.sidebar.begin_frame();
    let mut tree_action = None;
    let preferred = app.sidebar.preferred();
    let slide_x = (app.sidebar.width - preferred).min(0.0);
    let opacity = (app.sidebar.width / preferred.max(1.0)).clamp(0.0, 1.0);
    ui.row()
        .w(app.sidebar.width)
        .h_fill()
        .bg(bg)
        .overflow_hidden()
        .gap(0.0)
        .children(|ui| {
            ui.row()
                .w(preferred)
                .h_fill()
                .offset(slide_x, 0.0)
                .opacity(opacity)
                .gap(0.0)
                .children(|ui| {
                    ui.column().fill().h_fill().gap(0.0).children(|ui| {
                        sidebar_chrome::header(app, ui);
                        sidebar_chrome::mode_switch(app, ui);
                        nav_items(app, ui);
                        if app.agent_mode {
                            sidebar_agent::agent_history(app, ui);
                        } else {
                            tree_action = sidebar_tree::render(app, ui);
                        }
                        sidebar_footer::footer(app, ui);
                    });
                    app.sidebar.resize_handle(ui);
                });
        });
    app.sidebar.end_frame();
    if let Some(action) = tree_action {
        sidebar_rows::apply_tree_action(app, ui, action);
    }
    sidebar_rows::render_rename_dialog(app, ui);
    session_search::ui(app, ui);
}

fn start_new_conversation(app: &mut Piazza, ui: &mut Ui<'_>) {
    app.workbench.open = false;
    if app.agent_mode {
        app.workbench.choose(String::new());
    } else {
        app.fresh_session(ui);
    }
}

fn nav_items(app: &mut Piazza, ui: &mut Ui<'_>) {
    let hint = if cfg!(target_os = "macos") {
        "⌘N"
    } else {
        "Ctrl+N"
    };
    let new_hovered = app.sidebar.is_active_row("nav:new");
    let mut hover_new = false;
    let mut clicked_new = false;
    let mut open_tab: Option<WorkbenchTab> = None;
    let mut toggle_wb = false;
    let mut open_pkg = false;
    let attention_count = app.workbench.attention_count();
    ui.column()
        .w_fill()
        .pl(skin::layout().small)
        .pr(skin::layout().tiny)
        .gap(0.0)
        .children(|ui| {
            let agent_styled = app.agent_mode || app.workbench.open;
            let (clicked, hovered) = sidebar_agent::nav_row(
                ui,
                icons::COMPOSE,
                "新对话",
                new_hovered.then_some(hint),
                0,
                false,
                agent_styled,
            );
            clicked_new = clicked;
            hover_new = hovered;
            if app.agent_mode {
                let (att, _) = sidebar_agent::nav_row(
                    ui,
                    icons::INBOX,
                    "待处理",
                    None,
                    attention_count,
                    app.workbench.open && app.workbench.tab == WorkbenchTab::Attention,
                    true,
                );
                if att {
                    open_tab = Some(WorkbenchTab::Attention);
                }
                let (runs, _) = sidebar_agent::nav_row(
                    ui,
                    icons::ACTIVITY,
                    "后台与监听",
                    None,
                    0,
                    app.workbench.open && app.workbench.tab != WorkbenchTab::Attention,
                    true,
                );
                if runs {
                    open_tab = Some(WorkbenchTab::AllRuns);
                }
            } else {
                let (wb, _) = sidebar_agent::nav_row(
                    ui,
                    icons::BOARD,
                    "任务工作台",
                    None,
                    attention_count,
                    app.workbench.open,
                    agent_styled,
                );
                toggle_wb = wb;
                let (pkg, _) = sidebar_agent::nav_row(
                    ui,
                    icons::PACKAGE,
                    "扩展包",
                    None,
                    0,
                    false,
                    false,
                );
                open_pkg = pkg;
            }
        });
    if hover_new {
        app.sidebar.next_hovered = Some("nav:new".into());
    }
    if clicked_new {
        start_new_conversation(app, ui);
    }
    if let Some(tab) = open_tab {
        if app.workbench.open && app.workbench.tab == tab {
            app.workbench.open = false;
        } else {
            app.workbench.open_tab(tab);
        }
    }
    if toggle_wb {
        if app.workbench.open {
            app.workbench.open = false;
        } else {
            app.workbench.open_tab(if attention_count > 0 {
                WorkbenchTab::Attention
            } else {
                WorkbenchTab::AllRuns
            });
        }
    }
    if open_pkg {
        app.settings.open_packages();
    }
}
