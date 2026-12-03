use cpui::{CursorIcon, IconName, Ui};

use crate::{app::Piazza, codex_icons, sidebar_mascot, skin};

pub fn nav_row(
    ui: &mut Ui<'_>,
    icon: Option<IconName>,
    label: &str,
    hint: Option<&str>,
    active: bool,
) -> (bool, bool) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let hover_bg = if active {
        colors.selected
    } else {
        colors.sidebar_hover
    };
    let (_, row) = ui
        .row()
        .w_fill()
        .h(32.0)
        .px(layout.small)
        .gap(layout.small)
        .rounded(layout.row_radius)
        .when(active, |c| c.bg(colors.selected))
        .hover(|s| s.bg(hover_bg))
        .children_with_response(|ui| {
            if let Some(ic) = icon {
                ui.icon(ic).size(16).text_color(colors.primary).passive();
            } else {
                codex_icons::compose(ui, 16.0, colors.primary);
            }
            ui.text(label)
                .text_size(14.0)
                .text_color(colors.primary)
                .truncate()
                .w_fill();
            if let Some(h) = hint {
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
    let mut picked = None;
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
                .children(|ui| {
                    ui.text("编排会话")
                        .text_size(13.0)
                        .text_color(colors.tertiary)
                        .font_medium();
                });
            if app.workbench.snapshot.chats.is_empty() {
                ui.row().px(layout.small).py(layout.tiny).children(|ui| {
                    ui.text("暂无编排会话")
                        .text_size(13.0)
                        .text_color(colors.secondary);
                });
                return;
            }
            for chat in &app.workbench.snapshot.chats {
                let active = !app.workbench.open && app.workbench.selected == chat.id;
                let bg = if active {
                    colors.agent_tint
                } else {
                    colors.sidebar_hover
                };
                let fg = if active {
                    colors.agent_accent
                } else {
                    colors.sidebar_text
                };
                ui.key(&chat.id, |ui| {
                    let (_, row) = ui
                        .row()
                        .w_fill()
                        .h(layout.nav_row)
                        .px(layout.small)
                        .gap(layout.small)
                        .rounded(layout.row_radius)
                        .when(active, |c| c.bg(colors.agent_tint))
                        .hover(|s| s.bg(bg))
                        .children_with_response(|ui| {
                            sidebar_mascot::small(ui);
                            ui.text(&chat.title)
                                .text_size(14.0)
                                .text_color(fg)
                                .when(active, |t| t.font_medium())
                                .truncate()
                                .w_fill();
                        });
                    if row.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if row.clicked() {
                        picked = Some(chat.id.clone());
                    }
                });
            }
        });
    if let Some(id) = picked {
        app.workbench.open = false;
        app.workbench.choose(id);
    }
}
