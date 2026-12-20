use cpui::{CursorIcon, Ui};

use crate::{app::Piazza, sidebar_icons::Glyph, skin, workbench::chrome as agent_chrome};

pub fn nav_row(
    ui: &mut Ui<'_>,
    icon: Glyph,
    label: &str,
    hint: Option<&str>,
    badge_count: usize,
    active: bool,
    agent_styled: bool,
) -> (bool, bool) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let active_bg = colors.selected;
    let active_fg = colors.primary;
    let fg = if active { active_fg } else { colors.primary };
    let hover_bg = if active {
        active_bg
    } else {
        colors.sidebar_hover
    };
    let _ = agent_styled;
    let (_, row) = ui
        .row()
        .w_fill()
        .h(32.0)
        .px(layout.small)
        .gap(layout.small)
        .rounded(layout.row_radius)
        .when(active, |c| c.bg(active_bg))
        .hover(|s| s.bg(hover_bg))
        .children_with_response(|ui| {
            icon.show(ui, fg);
            ui.text(label)
                .text_size(14.0)
                .text_color(fg)
                .when(active && agent_styled, |t| t.font_medium())
                .truncate()
                .w_fill();
            if badge_count > 0 {
                agent_chrome::attention_badge(ui, badge_count);
            } else if let Some(h) = hint {
                ui.text(h).text_size(12.0).text_color(colors.tertiary);
            }
        });
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    (row.clicked(), row.hovered())
}

pub fn agent_history(app: &mut Piazza, ui: &mut Ui<'_>) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut picked: Option<(String, String)> = None;
    let current_ws = dunce::canonicalize(&app.cwd)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| app.cwd.clone());

    ui.scroll()
        .fill()
        .pt(layout.medium)
        .pl(layout.small)
        .pr(layout.tiny)
        .pb(layout.tiny)
        .gap(1.0)
        .children(|ui| {
            ui.row()
                .w_fill()
                .px(layout.small)
                .pb(layout.tiny)
                .items_center()
                .children(|ui| {
                    ui.text("对话")
                        .text_size(12.0)
                        .text_color(colors.tertiary)
                        .font_medium();
                });
            if app.workbench.snapshot.chats.is_empty() {
                ui.column()
                    .w_fill()
                    .px(layout.small)
                    .py(layout.small)
                    .children(|ui| {
                        ui.text("暂无历史对话")
                            .text_size(13.0)
                            .text_color(colors.tertiary);
                    });
                return;
            }
            for chat in &app.workbench.snapshot.chats {
                let active = !app.workbench.open && app.workbench.selected == chat.id;
                let bg = if active {
                    colors.selected
                } else {
                    colors.sidebar_hover
                };
                let fg = if active {
                    colors.primary
                } else {
                    colors.sidebar_text
                };
                let other_project = !current_ws.is_empty() && chat.workspace != current_ws;
                let has_attention = app
                    .workbench
                    .snapshot
                    .attention
                    .iter()
                    .any(|item| item.chat_id.as_deref() == Some(chat.id.as_str()));
                let has_running = app
                    .workbench
                    .snapshot
                    .active
                    .iter()
                    .any(|item| item.chat_id.as_deref() == Some(chat.id.as_str()));
                ui.key(&chat.id, |ui| {
                    let (_, row) = ui
                        .row()
                        .w_fill()
                        .h(layout.nav_row)
                        .px(layout.small)
                        .gap(layout.small)
                        .rounded(layout.row_radius)
                        .when(active, |c| c.bg(colors.selected))
                        .hover(|s| s.bg(bg))
                        .children_with_response(|ui| {
                            ui.text(&chat.title)
                                .text_size(13.5)
                                .text_color(fg)
                                .when(active, |t| t.font_medium())
                                .truncate()
                                .w_fill();
                            if has_attention {
                                agent_chrome::status_dot(
                                    ui,
                                    agent_chrome::amber_accent(ui.theme().is_dark()),
                                    true,
                                );
                            } else if has_running {
                                ui.spinner().size(10.0);
                            } else if other_project {
                                let ws = agent_chrome::workspace_name(&chat.workspace);
                                ui.text(ws)
                                    .text_size(10.5)
                                    .text_color(colors.tertiary)
                                    .no_shrink();
                            }
                        });
                    if row.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if row.clicked() {
                        picked = Some((chat.id.clone(), chat.workspace.clone()));
                    }
                });
            }
        });
    if let Some((id, ws)) = picked {
        app.workbench.choose_chat(id, ws);
    }
}
