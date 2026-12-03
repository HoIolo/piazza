use cpui::{Shortcut, Ui};

use crate::{app::Piazza, bottom_terminal, composer, context_bar, skin, timeline, topbar, welcome};

pub fn workspace(app: &mut Piazza, ui: &mut Ui<'_>) {
    if !app.agent_mode && !app.workbench.open && !app.settings.open {
        app.panel.open ^= ui.shortcut_pressed(Shortcut::command('\\'));
        app.terminal_open ^= ui.shortcut_pressed(Shortcut::command('t'));
    }
    let (layout, palette) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let left = app.sidebar.width.max(0.0);
    let pad_left = if app.sidebar.width < 1.0 {
        layout.small
    } else {
        0.0
    };
    let pad_right = (layout.small - app.panel.width).max(0.0);
    let avail = (ui.window_size().0 - left - pad_left - pad_right - app.panel.width).max(0.0);
    let width = avail.min(layout.content).max(layout.gutter * 2.0);
    let body_width = (width - layout.gutter * 2.0).max(0.0);
    let stage_bg = if app.agent_mode {
        palette.agent_canvas
    } else {
        palette.canvas
    };
    ui.column()
        .fill()
        .min_w(crate::workspace::CHAT_MIN_WIDTH)
        .pl(pad_left)
        .pr(pad_right)
        .pb(layout.small)
        .children(|ui| {
            topbar::ui(app, ui);
            ui.column()
                .fill()
                .items_center()
                .rounded(layout.surface)
                .border(1, palette.hairline)
                .bg(stage_bg)
                .children(|ui| chat_stage(app, ui, avail, width, body_width));
            bottom_terminal::render(app, ui, !app.agent_mode && !app.workbench.open);
        });
}

fn chat_stage(app: &mut Piazza, ui: &mut Ui<'_>, avail: f32, width: f32, body_width: f32) {
    if app.workbench.open || app.agent_mode {
        let model = app.chat.model.as_ref();
        return if app.workbench.open {
            app.workbench.workbench_ui(ui, &app.cwd, model)
        } else {
            app.workbench.agent_ui(ui, &app.cwd, model, body_width)
        };
    }
    app.render_chat_error(ui, body_width);
    let has_session = app.selected.is_some() || app.chat.session_file.is_some();
    let loading = app.chat.messages.is_empty()
        && !app.chat.busy()
        && app.chat.stream.is_empty()
        && has_session
        && (app.chat.connecting() || app.chat.loading_history);
    let empty =
        !loading && app.chat.messages.is_empty() && !app.chat.busy() && app.chat.stream.is_empty();
    let has_cwd = !app.cwd.is_empty();
    if loading {
        crate::chat_ui::skeleton::render(ui, width, avail);
    } else if empty {
        welcome::ui(app, ui, body_width);
    } else if timeline::ui_in_stage(&mut app.chat, ui, width, avail) {
        app.panel.open_review();
    }
    if has_cwd {
        crate::chat_ui::dialog_card::render_inline(&mut app.chat, ui, body_width);
        ui.column()
            .w(body_width)
            .items_center()
            .gap(0.0)
            .children(|ui| {
                if empty {
                    ui.column()
                        .w_fill()
                        .items_center()
                        .offset(0.0, 12.0)
                        .children(|ui| context_bar::ui(app, ui, body_width));
                }
                let out = composer::ui(
                    &mut app.chat,
                    ui,
                    body_width,
                    &app.project_trust,
                    &app.projects.groups,
                    0,
                );
                app.apply_composer(ui, out);
            });
    }
}
