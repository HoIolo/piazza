use cpui::{Color, CursorIcon, Rect, Ui};

use crate::{
    app::Piazza, codex_icons, sidebar_mascot, sidebar_state::SidebarState, skin, window_chrome,
};

pub fn header(app: &mut Piazza, ui: &mut Ui<'_>) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let left_pad = if cfg!(target_os = "macos") {
        76.0
    } else {
        layout.small
    };
    let mut open_search = false;
    let mut toggle_sidebar = false;
    ui.row()
        .w_fill()
        .h(layout.titlebar)
        .pl(left_pad)
        .pr(layout.tiny)
        .items_center()
        .children(|ui| {
            if !cfg!(target_os = "macos") {
                ui.row().pl(layout.small).children(|ui| {
                    ui.text("Piazza")
                        .text_size(14.0)
                        .font_medium()
                        .text_color(colors.sidebar_text);
                });
            }
            window_chrome::drag_spacer(ui);
            ui.row().gap(2.0).items_center().children(|ui| {
                open_search =
                    header_icon_btn(&mut app.sidebar, ui, "hdr:search", codex_icons::search);
                toggle_sidebar =
                    header_icon_btn(&mut app.sidebar, ui, "hdr:toggle", codex_icons::panel_left);
            });
        });
    if open_search {
        ui.open_dialog("sessions-search");
    }
    if toggle_sidebar {
        app.sidebar.toggle();
    }
}

fn header_icon_btn(
    state: &mut SidebarState,
    ui: &mut Ui<'_>,
    key: &str,
    paint: fn(&mut Ui<'_>, f32, Color),
) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let fg = if state.is_active_row(key) {
        colors.primary
    } else {
        colors.secondary
    };
    let (_, resp) = ui
        .row()
        .w(28.0)
        .h(28.0)
        .center()
        .rounded(skin::layout().item_radius)
        .hover(|s| s.bg(colors.sidebar_hover))
        .children_with_response(|ui| paint(ui, 20.0, fg));
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
        state.next_hovered = Some(key.to_owned());
    }
    resp.clicked()
}

pub fn mode_switch(app: &mut Piazza, ui: &mut Ui<'_>) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let bg_active = !app.workbench.snapshot.live.is_empty();
    ui.row()
        .w_fill()
        .pl(layout.gutter)
        .pr(layout.medium)
        .pb(layout.small)
        .children(|ui| {
            ui.row()
                .w_fill()
                .p(layout.tiny)
                .gap(layout.tiny)
                .rounded(layout.row_radius)
                .border(1, colors.border)
                .bg(colors.hover)
                .children(|ui| {
                    for (is_agent, label, key) in [
                        (false, "开发会话", "mode:dev"),
                        (true, "任务编排", "mode:agent"),
                    ] {
                        let active = app.agent_mode == is_agent;
                        let hovered = app.sidebar.is_active_row(key);
                        let (_, item) = ui
                            .row()
                            .w_fill()
                            .h(layout.large)
                            .gap(layout.tiny)
                            .center()
                            .rounded(layout.tree_radius)
                            .when(active, |c| c.bg(colors.input).shadow_sm())
                            .children_with_response(|ui| {
                                if is_agent {
                                    sidebar_mascot::small(ui);
                                }
                                let fg = if active || hovered {
                                    colors.primary
                                } else {
                                    colors.secondary
                                };
                                ui.text(label).text_size(12.0).text_color(fg);
                                if is_agent && bg_active {
                                    let accent = colors.agent_accent;
                                    ui.canvas(4.0, 4.0).passive().paint(move |p| {
                                        p.rounded(Rect::new(0.0, 0.0, 4.0, 4.0), 2.0, accent);
                                    });
                                }
                            });
                        if item.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                            app.sidebar.next_hovered = Some(key.into());
                        }
                        if item.clicked() {
                            app.agent_mode = is_agent;
                            app.workbench.open = false;
                        }
                    }
                });
        });
}
