use cpui::{Color, CursorIcon, IconName, Ui};

use crate::{app::Piazza, codex_icons, skin, window_chrome::WORKSPACE_TOOLS_WIDTH};

pub fn extra_width(app: &Piazza) -> f32 {
    if !app.cu.windows.is_empty() && !app.cu.preview_open {
        30.0
    } else {
        0.0
    }
}

pub fn width(app: &Piazza) -> f32 {
    WORKSPACE_TOOLS_WIDTH + extra_width(app)
}

/// Exact React `WorkspaceControls.tsx`: pinned top-right optional CU reopen + `PanelBottom` + `PanelRight`.
pub fn render(app: &mut Piazza, ui: &mut Ui<'_>) {
    let h = skin::layout().titlebar;
    let show_cu = !app.cu.windows.is_empty() && !app.cu.preview_open;
    let has_active_cu = app.cu.windows.iter().any(|w| w.active);
    ui.row()
        .w(width(app))
        .h(h)
        .gap(2.0)
        .items_center()
        .justify_end()
        .children(|ui| {
            if show_cu && cu_reopen_btn(ui, has_active_cu) {
                app.cu.preview_open = true;
            }
            if tool_icon_btn(ui, "wc-term", app.terminal_open, codex_icons::panel_bottom) {
                app.terminal_open = !app.terminal_open;
            }
            if tool_icon_btn(ui, "wc-panel", app.panel.open, codex_icons::panel_right) {
                app.panel.open = !app.panel.open;
            }
        });
}

fn cu_reopen_btn(ui: &mut Ui<'_>, active: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let hovered = ui.local("tbtn-cu-hov", || false);
    let fg = if hovered {
        colors.primary
    } else {
        colors.secondary
    };
    let dot = if active {
        colors.diff_del
    } else {
        colors.diff_add
    };
    let (_, resp) = ui
        .row()
        .w(28.0)
        .h(28.0)
        .center()
        .rounded(skin::layout().item_radius)
        .hover(|s| s.bg(colors.sidebar_hover))
        .children_with_response(|ui| {
            ui.stack().size(18.0, 18.0).children(|ui| {
                ui.row().size(18.0, 18.0).center().children(|ui| {
                    ui.icon(IconName::Monitor).size(15).text_color(fg).passive();
                });
                ui.row()
                    .size(6.0, 6.0)
                    .rounded(999.0)
                    .bg(dot)
                    .offset(12.0, 1.0)
                    .children(|_| {});
            });
        });
    ui.local_mut("tbtn-cu-hov", || false, |h| *h = resp.hovered());
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

fn tool_icon_btn(
    ui: &mut Ui<'_>,
    key: &str,
    active: bool,
    paint: fn(&mut Ui<'_>, f32, Color),
) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let hovered = ui.local(("tbtn-hov", key), || false);
    let fg = if active || hovered {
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
        .when(active, |c| c.bg(colors.selected))
        .hover(|s| {
            s.bg(if active {
                colors.selected
            } else {
                colors.sidebar_hover
            })
        })
        .children_with_response(|ui| paint(ui, 20.0, fg));
    ui.local_mut(("tbtn-hov", key), || false, |h| *h = resp.hovered());
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}
