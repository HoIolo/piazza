use crate::sidebar_icons as icons;
use cpui::{CursorIcon, Ui};

use crate::{
    sidebar_menus, sidebar_state::SidebarState, sidebar_title, sidebar_tree::TreeAction, skin,
};

#[allow(clippy::too_many_arguments)]
pub fn session_row(
    state: &mut SidebarState,
    ui: &mut Ui<'_>,
    cwd: &str,
    path: &str,
    title: &str,
    selected: bool,
    pinned: bool,
    running: bool,
    waiting_input: bool,
) -> Option<TreeAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let key = format!("sess:{path}");
    let show_hover = state.is_active_row(&key);
    let menu_open = state.open_menu.as_deref() == Some(key.as_str());
    let highlighted = selected || show_hover || menu_open;
    let row_bg = if highlighted {
        colors.sidebar.mix(
            colors.sidebar_highlight.alpha(1.0),
            colors.sidebar_highlight.a,
        )
    } else {
        colors.sidebar
    };
    let mut pin_clicked = false;
    let mut control_pressed = false;
    let mut more_resp = None;
    let opacity = state.drag.opacity(ui, path, false);
    let (_, row) = ui
        .row()
        .opacity(opacity)
        .w_fill()
        .h(layout.nav_row)
        .pl(layout.small)
        .pr(if show_hover {
            layout.tiny
        } else {
            layout.small
        })
        .gap(layout.small)
        .rounded(layout.row_radius)
        .when(selected || menu_open, |c| c.bg(colors.sidebar_highlight))
        .hover(|s| s.bg(colors.sidebar_highlight))
        .children_with_response(|ui| {
            if pinned {
                icons::PIN.show(ui, colors.tertiary);
            }
            sidebar_title::session_title(&mut state.marquee, ui, &key, title, show_hover, row_bg);
            if show_hover {
                ui.row().gap(2.0).items_center().children(|ui| {
                    let pin = sidebar_menus::pin_action(ui);
                    control_pressed = pin.pressed();
                    pin_clicked = pin.clicked();
                    more_resp = Some(sidebar_menus::more_action(ui, menu_open));
                });
            } else if waiting_input {
                icons::PROMPT.show(ui, colors.badge_input_text);
            } else if running {
                running_ring(ui);
            }
        });
    if !menu_open && !control_pressed && !more_resp.as_ref().is_some_and(cpui::Response::pressed) {
        state.drag.press(ui, &row, Some(cwd), path, title, pinned);
    }
    state.drag.target(Some(cwd), path, pinned, row.rect());
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
        state.next_hovered = Some(key.clone());
    }
    let mut action = None;
    if let Some(trigger) = &more_resp {
        action = sidebar_menus::session_menu(state, ui, trigger, &key, path, title, pinned);
    }
    if action.is_none() {
        if pin_clicked {
            action = Some(TreeAction::PinSession(path.to_owned()));
        } else if row.clicked() && !more_resp.as_ref().is_some_and(cpui::Response::clicked) {
            action = Some(TreeAction::Switch(
                cwd.to_owned(),
                Some(path.to_owned()),
                title.to_owned(),
            ));
        }
    }
    action
}

/// A quiet track and a single round-ended arc in the original spinner slot.
pub(crate) fn running_ring(ui: &mut Ui<'_>) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let size = ui.theme().font_size + 2.0;
    let ink = skin::palette(ui.theme().is_dark()).blue;
    let phase = if ui.theme().motion > 0.0 {
        ui.request_repaint();
        let period = crate::skin_tokens::token("dur-spin", false)
            .trim_end_matches('s')
            .parse::<f32>()
            .expect("spin duration");
        (ui.elapsed().as_secs_f32() / (2.0 * period)).fract() * TAU
    } else {
        0.0
    };
    ui.canvas(size, size).passive().paint(move |p| {
        let c = size * 0.5;
        let radius = size * 0.38;
        let stroke = size * 0.105;
        let start = phase - FRAC_PI_2;
        let end = start + TAU * (0.37 + 0.12 * phase.sin());
        p.circle((c, c), radius, stroke, ink.alpha(0.16));
        p.strokes(&[cpui::Stroke::Arc(c, c, radius, start, end)], stroke, ink);
    });
}
