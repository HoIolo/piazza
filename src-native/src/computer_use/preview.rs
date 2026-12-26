use cpui::{CursorIcon, Place, Ui};

use super::{
    ComputerUse,
    model::{ControlledWindow, order_windows},
    preview_bar::{render_toolbar, update_drag},
    preview_card::{CardAction, render_card},
};
use crate::{
    chat_ui::motion::ease_out,
    skin,
    skin_tokens::{motion_factor, px},
};

const WIDTH: f32 = 304.0;

pub fn render(cu: &mut ComputerUse, ui: &mut Ui<'_>) {
    if cu.windows.is_empty() {
        cu.dragging = false;
        return;
    }
    let progress = ui.animate_curve(
        "cu-preview-open",
        f32::from(cu.preview_open),
        motion_factor("dur-base"),
        ease_out,
    );
    if progress <= 0.01 && !cu.preview_open {
        return;
    }
    let layout = skin::layout();
    let (win_w, win_h) = ui.window_size();
    let default = (
        (win_w - WIDTH - layout.gutter).max(8.0),
        layout.titlebar + layout.small,
    );
    let (raw_x, raw_y) = cu.position.unwrap_or(default);
    let x = raw_x.clamp(8.0, (win_w - WIDTH - 8.0).max(8.0));
    let y = raw_y.clamp(8.0, (win_h - 120.0).max(8.0));
    let max_body_h = (win_h - y - 64.0).max(160.0);
    let ordered = order_windows(&cu.windows, cu.focused_id);
    let count = ordered.len();
    let slide = if cu.dragging {
        0.0
    } else {
        -10.0 * (1.0 - progress)
    };
    let (mut action, mut toggle_expand, mut close_preview) = (None, false, false);
    let mut drag = (false, false);

    ui.overlay(Place::Exact(x, y + slide))
        .occludes_native()
        .w(WIDTH)
        .opacity(progress)
        .disabled(!cu.preview_open)
        .children(|ui| {
            ui.column().w_fill().gap(layout.small).children(|ui| {
                drag = render_toolbar(
                    ui,
                    count,
                    cu.expanded,
                    &mut toggle_expand,
                    &mut close_preview,
                );
                if cu.expanded && count > 1 {
                    ui.scroll().w_fill().max_h(max_body_h).children(|ui| {
                        ui.column().w_fill().gap(layout.small).children(|ui| {
                            for win in &ordered {
                                if let Some(a) = render_card(
                                    ui,
                                    win,
                                    cu.frames.get(&win.window_id),
                                    cu.icons.get(&win.window_id),
                                    false,
                                ) {
                                    action = Some(a);
                                }
                            }
                        });
                    });
                } else if let Some(front) = ordered.first() {
                    if let Some(a) = render_card(
                        ui,
                        front,
                        cu.frames.get(&front.window_id),
                        cu.icons.get(&front.window_id),
                        false,
                    ) {
                        action = Some(a);
                    }
                    if count > 1 {
                        render_stack_bar(ui, &ordered[1..], &mut action);
                    }
                }
            });
        });

    update_drag(cu, ui, drag, (x, y), (win_w, win_h), WIDTH);
    if toggle_expand {
        cu.expanded = !cu.expanded;
    }
    if close_preview {
        cu.preview_open = false;
    }
    match action {
        Some(CardAction::BringToFront(id)) => cu.focused_id = Some(id),
        Some(CardAction::Focus(id)) => cu.focus_window(id),
        Some(CardAction::Stop(id)) => cu.unwatch_window(id),
        None => {}
    }
}

fn render_stack_bar(ui: &mut Ui<'_>, rest: &[ControlledWindow], action: &mut Option<CardAction>) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row().w_fill().gap(px("sp-1")).children(|ui| {
        for win in rest.iter().take(2) {
            let (_, pill) = ui
                .row()
                .w_fill()
                .py(5.0)
                .px(10.0)
                .items_center()
                .rounded(10.0)
                .bg(colors.surface)
                .border(1, colors.border_strong)
                .hover(|s| s.border(1, colors.blue))
                .children_with_response(|ui| {
                    ui.text(&win.app_name)
                        .text_size(11.0)
                        .font_medium()
                        .text_color(colors.secondary)
                        .truncate();
                });
            if pill.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if pill.clicked() {
                *action = Some(CardAction::BringToFront(win.window_id));
            }
        }
    });
}
