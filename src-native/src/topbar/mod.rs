pub mod env;
pub mod icons;
pub mod open;
pub mod session;
pub mod workspace_controls;

use cpui::{CursorIcon, IconName, Key, Ui};
use serde_json::json;

use crate::{
    app::Piazza, form_controls, sidebar_icons, skin, window_chrome, workbench::chrome as agent_chrome,
};

pub fn ui(app: &mut Piazza, ui: &mut Ui<'_>) {
    let layout = skin::layout();
    let pl = if !app.sidebar.open && app.sidebar.width < 12.0 && cfg!(target_os = "macos") {
        84.0
    } else {
        layout.gutter
    };
    let normal = !app.agent_mode && !app.workbench.open;
    let pr = if !app.panel.open && normal {
        window_chrome::top_right_reserve() + workspace_controls::extra_width(app) + layout.small
    } else if !normal {
        window_chrome::controls_width() + layout.small
    } else {
        layout.small
    };
    window_chrome::drag_titlebar(ui, layout.titlebar, |ui| {
        ui.row()
            .w_fill()
            .h_fill()
            .pl(pl)
            .pr(pr)
            .gap(layout.medium)
            .items_center()
            .children(|ui| {
                if !app.sidebar.open && app.sidebar.width < 12.0 {
                    sidebar_expand_btn(app, ui);
                }
                if app.workbench.open {
                    workbench_header(app, ui);
                } else if app.agent_mode {
                    agent_header(app, ui);
                } else if !app.cwd.is_empty() {
                    title_area(app, ui);
                }
                // Guarantee visible blank drag room in the middle topbar even with long titles.
                ui.row().fill().min_w(48.0).children(|_| {});
                right_tools(app, ui, normal);
            });
    });
}

fn agent_header(app: &Piazza, ui: &mut Ui<'_>) {
    let colors = skin::palette(ui.theme().is_dark());
    let title = app.workbench.active_title().unwrap_or("新任务");
    ui.row().gap(6.0).items_center().children(|ui| {
        ui.text(title)
            .text_size(14.0)
            .font_medium()
            .text_color(colors.primary)
            .truncate();
    });
}

fn workbench_header(app: &Piazza, ui: &mut Ui<'_>) {
    let colors = skin::palette(ui.theme().is_dark());
    let title = match app.workbench.tab {
        crate::workbench::WorkbenchTab::Attention => "待处理",
        crate::workbench::WorkbenchTab::AllRuns
        | crate::workbench::WorkbenchTab::Agents
        | crate::workbench::WorkbenchTab::Sources => "后台与监听",
    };
    ui.row().gap(8.0).items_center().children(|ui| {
        ui.text(title)
            .text_size(14.0)
            .font_medium()
            .text_color(colors.primary);
    });
}

fn sidebar_expand_btn(app: &mut Piazza, ui: &mut Ui<'_>) {
    let colors = skin::palette(ui.theme().is_dark());
    let hovered = ui.local("tb-side-hov", || false);
    let fg = if hovered {
        colors.primary
    } else {
        colors.secondary
    };
    let (_, btn) = ui
        .row()
        .w(28.0)
        .h(28.0)
        .center()
        .rounded(skin::layout().item_radius)
        .hover(|s| s.bg(colors.sidebar_hover))
        .children_with_response(|ui| sidebar_icons::PANEL.show(ui, fg));
    ui.local_mut("tb-side-hov", || false, |h| *h = btn.hovered());
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if btn.clicked() {
        app.sidebar.toggle();
    }
}

fn title_area(app: &mut Piazza, ui: &mut Ui<'_>) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.row().gap(layout.small).items_center().children(|ui| {
        icons::folder(ui, 18.0, colors.secondary);
        let current_title = app.session_title();
        if app.renaming {
            let input = form_controls::text_input(ui, &mut app.rename_draft)
                .w(200.0)
                .compact()
                .autofocus()
                .show();
            if input.submitted() {
                commit_rename(app);
            } else if ui.input().keys.contains(&Key::Escape) {
                app.renaming = false;
            }
            return;
        }
        let can_rename = app.chat.session_file.is_some();
        let (_, title_resp) = ui
            .row()
            .px(4.0)
            .py(2.0)
            .rounded(6.0)
            .when(can_rename, |r| r.hover(|s| s.bg(colors.sidebar_hover)))
            .children_with_response(|ui| {
                ui.text(&current_title)
                    .text_size(14.0)
                    .font_medium()
                    .text_color(colors.primary)
                    .truncate();
            });
        window_chrome::drag_on_move(ui, &title_resp, "topbar-title");
        if title_resp.double_clicked() && can_rename {
            (app.rename_draft, app.renaming) = (current_title, true);
        } else if title_resp.double_clicked() && !can_rename {
            ui.toggle_maximize_window();
        }
        session::render(app, ui);
    });
}

fn commit_rename(app: &mut Piazza) {
    let name = app.rename_draft.trim().to_owned();
    if !name.is_empty() {
        // session_info_changed updates both title and sidebar after Pi persists the name.
        app.chat
            .send_command(json!({ "type": "set_session_name", "id": "rename", "name": name }));
    }
    app.renaming = false;
}

fn right_tools(app: &mut Piazza, ui: &mut Ui<'_>, normal: bool) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row()
        .gap(skin::layout().tiny)
        .items_center()
        .children(|ui| {
            if app.workbench.open {
                if topbar_pill(ui, IconName::ArrowLeft, "返回对话", false, false) {
                    app.workbench.open = false;
                    app.agent_mode = true;
                }
            } else if app.agent_mode {
                let att = app.workbench.attention_count();
                let running = app.workbench.running_count();
                if att > 0 || running > 0 || app.workbench.show_hud {
                    let label = match (running, att) {
                        (r, a) if r > 0 && a > 0 => format!("{r} 运行中 · {a} 待处理"),
                        (_, a) if a > 0 => format!("{a} 项待处理"),
                        (r, _) if r > 0 => format!("{r} 个任务运行中"),
                        _ => "任务抽屉".into(),
                    };
                    if topbar_status_pill(
                        ui,
                        &label,
                        running > 0,
                        att > 0,
                        app.workbench.show_hud,
                    ) {
                        app.workbench.show_hud = !app.workbench.show_hud;
                    }
                }
            } else if !app.cwd.is_empty() && normal {
                open::button(app, ui);
                env::menu(app, ui);
            }
            if normal
                && !app.cwd.is_empty()
                && !app.chat.connected
                && !app.chat.sleeping
                && !app.chat.connecting()
                && !app.chat.busy()
                && ui.button("重新连接").small().ghost().clicked()
            {
                app.reconnect(&ui.waker());
            }
        });
    let _ = colors;
}

fn topbar_pill(ui: &mut Ui<'_>, icon: IconName, label: &str, active: bool, warm: bool) -> bool {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let accent = if warm {
        agent_chrome::amber_accent(dark)
    } else {
        colors.agent_accent
    };
    let fg = if active || warm {
        accent
    } else {
        colors.secondary
    };
    let bg = if active {
        accent.alpha(if dark { 0.18 } else { 0.11 })
    } else if warm {
        accent.alpha(if dark { 0.14 } else { 0.09 })
    } else {
        colors.surface.alpha(0.0)
    };
    let (_, btn) = ui
        .row()
        .h(26.0)
        .px(9.0)
        .gap(5.0)
        .items_center()
        .rounded(999.0)
        .bg(bg)
        .border(
            1,
            if active || warm {
                accent.alpha(0.32)
            } else {
                colors.border
            },
        )
        .hover(|s| s.bg(colors.hover).border(1, colors.border_strong))
        .children_with_response(|ui| {
            ui.icon(icon).size(13).text_color(fg).passive();
            ui.text(label)
                .text_size(12.0)
                .font_medium()
                .text_color(fg)
                .no_shrink();
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    btn.clicked()
}

fn topbar_status_pill(
    ui: &mut Ui<'_>,
    label: &str,
    running: bool,
    has_attention: bool,
    open: bool,
) -> bool {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let accent = if has_attention {
        agent_chrome::amber_accent(dark)
    } else {
        colors.agent_accent
    };
    let bg = if open {
        accent.alpha(if dark { 0.20 } else { 0.13 })
    } else {
        accent.alpha(if dark { 0.12 } else { 0.08 })
    };
    let (_, btn) = ui
        .row()
        .h(26.0)
        .px(10.0)
        .gap(6.0)
        .items_center()
        .rounded(999.0)
        .bg(bg)
        .border(1, accent.alpha(if open { 0.42 } else { 0.24 }))
        .hover(|s| s.bg(accent.alpha(if dark { 0.24 } else { 0.16 })))
        .children_with_response(|ui| {
            if running {
                ui.spinner().size(11.0);
            } else {
                agent_chrome::status_dot(ui, accent, has_attention);
            }
            ui.text(label)
                .text_size(12.0)
                .font_medium()
                .text_color(accent)
                .no_shrink();
            ui.icon(IconName::PanelRight)
                .size(12)
                .text_color(accent.alpha(0.85))
                .passive();
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    btn.clicked()
}
