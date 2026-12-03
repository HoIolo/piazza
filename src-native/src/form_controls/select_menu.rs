use std::fmt::Display;

use cpui::{Align, CursorIcon, IconName, Response, Side, Sizing, Ui};

use super::{FOCUS_RING_W, FieldChrome};
use crate::{skin, skin_tokens::px};

pub(super) fn trigger_button(
    ui: &mut Ui<'_>,
    shown: &str,
    empty: bool,
    height: f32,
    fixed_or_full: bool,
    disabled: bool,
    was_open: bool,
    chrome: FieldChrome,
) -> Response {
    let colors = skin::palette(ui.theme().is_dark());
    let bg = match (disabled, was_open) {
        (true, _) => chrome.bg_disabled,
        (false, true) => chrome.bg_focus,
        (false, false) => chrome.bg,
    };
    let border = if was_open {
        chrome.border_focus
    } else {
        chrome.border
    };
    let row = ui
        .row()
        .h(height)
        .pl(12.0)
        .pr(10.0)
        .gap(8.0)
        .items_center()
        .rounded(chrome.radius)
        .bg(bg)
        .border(1, border)
        .when(was_open, |r| r.ring(FOCUS_RING_W, chrome.ring))
        .disabled(disabled)
        .as_button(shown, Some(was_open))
        .when(!disabled && !was_open, |r| {
            r.hover(|s| s.border(1, chrome.border_hover).bg(chrome.bg_focus))
        });
    let row = if fixed_or_full {
        row.w_fill()
    } else {
        row.min_w(116.0).max_w(320.0)
    };
    let (_, trigger) = row.children_with_response(|ui| {
        let fg = if empty {
            colors.tertiary
        } else {
            colors.primary
        };
        {
            let mut txt = ui
                .text(shown)
                .text_size(px("fs-desc"))
                .text_color(fg)
                .truncate();
            if !empty {
                txt = txt.font_medium();
            }
            if fixed_or_full {
                let _ = txt.w_fill();
            }
        }
        if !fixed_or_full {
            ui.spacer();
        }
        let ch = if was_open {
            IconName::ChevronUp
        } else {
            IconName::ChevronDown
        };
        ui.icon(ch).size(14).text_color(colors.secondary).passive();
    });
    if !disabled && trigger.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    trigger
}

pub(super) fn render_popover<V, T: Display>(
    ui: &mut Ui<'_>,
    trigger: &Response,
    options: &[(V, T)],
    current: Option<usize>,
    align: Align,
) -> (bool, Option<usize>) {
    let (colors, layout) = (skin::palette(ui.theme().is_dark()), skin::layout());
    let (mut open_now, mut picked) = (false, None);
    ui.popover(trigger)
        .side(Side::Bottom)
        .align(align)
        .w(trigger.rect().w.max(168.0))
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.item_radius + 4.0,
            colors.popover_shadow,
        )
        .children(|ui| {
            open_now = true;
            ui.scroll().w_fill().max_h(280.0).gap(2.0).children(|ui| {
                for (idx, (_, label)) in options.iter().enumerate() {
                    if option_row(ui, &label.to_string(), current == Some(idx)) {
                        picked = Some(idx);
                        ui.close_popover();
                    }
                }
            });
        });
    (open_now, picked)
}

fn option_row(ui: &mut Ui<'_>, label: &str, selected: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, row) = ui
        .row()
        .w(Sizing::FILL)
        .h(32.0)
        .px(10.0)
        .gap(8.0)
        .items_center()
        .rounded(skin::layout().tree_radius)
        .when(selected, |r| r.bg(colors.hover))
        .hover(|s| s.bg(colors.sidebar_hover))
        .children_with_response(|ui| {
            {
                let mut txt = ui
                    .text(label)
                    .text_size(px("fs-desc"))
                    .text_color(colors.primary)
                    .truncate()
                    .w_fill();
                if selected {
                    txt = txt.font_medium();
                }
                let _ = txt;
            }
            if selected {
                ui.icon(IconName::Check)
                    .size(14)
                    .text_color(colors.blue)
                    .passive();
            }
        });
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    row.clicked()
}
