pub mod env;
pub mod icons;
pub mod open;
pub mod session;
pub mod workspace_controls;

use cpui::{CursorIcon, Key, Ui};
use serde_json::json;

use crate::{app::Piazza, codex_icons, form_controls, skin, window_chrome};

pub fn ui(app: &mut Piazza, ui: &mut Ui<'_>) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let pl = if !app.sidebar.open && app.sidebar.width < 12.0 && cfg!(target_os = "macos") {
        84.0
    } else {
        layout.gutter
    };
    let normal = !app.agent_mode && !app.workbench.open;
    let pr = if !app.panel.open && normal {
        window_chrome::top_right_reserve() + workspace_controls::extra_width(app) + layout.small
    } else {
        layout.small
    };
    ui.row()
        .w_fill()
        .h(layout.titlebar)
        .pl(pl)
        .pr(pr)
        .gap(layout.medium)
        .items_center()
        .children(|ui| {
            if !app.sidebar.open && app.sidebar.width < 12.0 {
                sidebar_expand_btn(app, ui);
            }
            if !app.cwd.is_empty() && !app.workbench.open {
                title_area(app, ui);
            } else if app.workbench.open {
                ui.text("任务工作台")
                    .text_size(14.0)
                    .font_medium()
                    .text_color(colors.primary);
            }
            window_chrome::drag_spacer(ui);
            right_tools(app, ui, normal);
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
        .children_with_response(|ui| codex_icons::panel_left(ui, 20.0, fg));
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
                commit_rename(app, ui);
            } else if ui.input().keys.contains(&Key::Escape) {
                app.renaming = false;
            }
            return;
        }
        let (_, title_resp) = ui
            .row()
            .px(4.0)
            .py(2.0)
            .rounded(6.0)
            .hover(|s| s.bg(colors.sidebar_hover))
            .children_with_response(|ui| {
                ui.text(&current_title)
                    .text_size(14.0)
                    .font_medium()
                    .text_color(colors.primary)
                    .truncate();
            });
        if title_resp.double_clicked() && app.chat.session_file.is_some() {
            (app.rename_draft, app.renaming) = (current_title, true);
        }
        session::render(app, ui);
    });
}

fn commit_rename(app: &mut Piazza, ui: &mut Ui<'_>) {
    let name = app.rename_draft.trim().to_owned();
    if !name.is_empty() {
        app.title.clone_from(&name);
        app.chat.session_name = Some(name.clone());
        app.chat
            .send_command(json!({ "type": "set_session_name", "id": "rename", "name": name }));
        app.projects.refresh(&ui.waker());
    }
    app.renaming = false;
}

fn right_tools(app: &mut Piazza, ui: &mut Ui<'_>, normal: bool) {
    ui.row()
        .gap(skin::layout().tiny)
        .items_center()
        .children(|ui| {
            if !app.cwd.is_empty() && normal {
                open::button(app, ui);
                env::menu(app, ui);
            }
            if !app.cwd.is_empty()
                && !app.chat.connected
                && !app.chat.busy()
                && ui.button("重新连接").small().ghost().clicked()
            {
                app.reconnect(&ui.waker());
            }
        });
}
