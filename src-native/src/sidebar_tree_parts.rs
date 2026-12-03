use cpui::{CursorIcon, IconName, Rect, Ui};

use crate::{sidebar_state::SidebarState, skin};

pub fn group_header(state: &mut SidebarState, ui: &mut Ui<'_>) -> bool {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let hovered_hdr = state.is_active_row("group:projects");
    let hovered_plus = state.is_active_row("group:plus");
    let (mut add, mut toggled) = (false, false);
    ui.column().w_fill().pb(layout.tiny).children(|ui| {
        let (_, row) = ui
            .row()
            .w_fill()
            .h(layout.nav_row)
            .px(layout.small)
            .items_center()
            .children_with_response(|ui| {
                let (_, toggle) = ui
                    .row()
                    .gap(layout.tiny)
                    .items_center()
                    .children_with_response(|ui| {
                        ui.text("项目")
                            .text_size(14.0)
                            .font_medium()
                            .text_color(colors.sidebar_muted);
                        if !state.projects_open {
                            ui.icon(IconName::ChevronRight)
                                .size(12)
                                .text_color(colors.sidebar_muted)
                                .passive();
                        }
                    });
                if toggle.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                toggled = toggle.clicked();
                ui.spacer();
                if hovered_hdr || hovered_plus {
                    let plus_fg = if hovered_plus {
                        colors.primary
                    } else {
                        colors.sidebar_muted
                    };
                    let (_, plus) = ui
                        .row()
                        .w(22.0)
                        .h(22.0)
                        .center()
                        .rounded(6.0)
                        .hover(|s| s.bg(colors.selected))
                        .children_with_response(|ui| {
                            ui.icon(IconName::Plus)
                                .size(16)
                                .text_color(plus_fg)
                                .passive();
                        });
                    if plus.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                        state.next_hovered = Some("group:plus".into());
                    }
                    add = plus.clicked();
                }
            });
        if row.hovered() && state.next_hovered.is_none() {
            state.next_hovered = Some("group:projects".into());
        }
    });
    if toggled {
        state.projects_open = !state.projects_open;
    }
    add
}

pub fn skeleton(ui: &mut Ui<'_>) {
    let layout = skin::layout();
    let bar = skin::palette(ui.theme().is_dark()).hover;
    let draw = |ui: &mut Ui<'_>, w: f32, h: f32| {
        ui.canvas(w, h).passive().paint(move |p| {
            p.rounded(Rect::new(0.0, 0.0, w, h), h * 0.5, bar);
        });
    };
    for proj_w in [116.0_f32, 86.0] {
        ui.column().w_fill().pb(layout.small).children(|ui| {
            ui.row()
                .w_fill()
                .h(layout.nav_row)
                .px(layout.small)
                .gap(layout.small)
                .items_center()
                .children(|ui| {
                    draw(ui, 16.0, 16.0);
                    draw(ui, proj_w, 13.0);
                });
            ui.column()
                .pl(layout.nav_indent - layout.small)
                .gap(1.0)
                .children(|ui| {
                    for row_w in [148.0_f32, 118.0, 92.0] {
                        ui.row()
                            .w_fill()
                            .h(layout.nav_row)
                            .px(layout.small)
                            .items_center()
                            .children(|ui| {
                                draw(ui, row_w, 13.0);
                            });
                    }
                });
        });
    }
}

pub fn more_button(state: &mut SidebarState, ui: &mut Ui<'_>, cwd: &str, label: &str) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let key = format!("more:{cwd}");
    let fg = if state.is_active_row(&key) {
        colors.primary
    } else {
        colors.sidebar_muted
    };
    let mut clicked = false;
    ui.column().pt(skin::layout().tiny).children(|ui| {
        let (_, resp) = ui
            .row()
            .h(28.0)
            .px(skin::layout().small)
            .items_center()
            .children_with_response(|ui| {
                ui.text(label).text_size(14.0).text_color(fg);
            });
        if resp.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
            state.next_hovered = Some(key);
        }
        clicked = resp.clicked();
    });
    clicked
}
