use cpui::{CursorIcon, IconName, Ui};

use super::state::QuestionDraft;
use crate::skin;

pub fn render_custom_row(
    ui: &mut Ui<'_>,
    draft: &mut QuestionDraft,
    active: bool,
    submit_label: &str,
    advance_now: &mut bool,
    dismiss: &mut bool,
) -> bool {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let prev_empty = draft.custom.is_empty();
    let focused_prev = ui.local("qcustom-focused", || false);
    let mut focused = false;
    let border_color = if focused_prev {
        colors.border_strong
    } else {
        colors.surface.alpha(0.0)
    };
    ui.row()
        .w_fill()
        .min_h(32.0)
        .px(layout.small)
        .py(layout.tiny)
        .gap(layout.small)
        .items_center()
        .rounded(layout.surface)
        .border(1, border_color)
        .when(active && !focused_prev, |c| c.bg(colors.hover))
        .hover(|s| s.bg(colors.hover))
        .children(|ui| {
            ui.icon(IconName::Edit)
                .size(14)
                .text_color(colors.tertiary)
                .passive();
            let resp = ui
                .text_input(&mut draft.custom)
                .placeholder("否，并告诉我应该怎么做得不同")
                .small()
                .bare()
                .w_fill()
                .response();
            focused = resp.focused();
            if resp.submitted() && !draft.custom.trim().is_empty() {
                *advance_now = true;
            }
            if prev_empty && !draft.custom.is_empty() {
                draft.selected.clear();
            }
            let has_text = !draft.custom.trim().is_empty();
            let (bg, fg, border) = if has_text {
                (colors.send_btn, colors.text_on_dark, colors.send_btn)
            } else {
                (colors.surface, colors.primary, colors.border)
            };
            let (_, btn) = ui
                .row()
                .h(26.0)
                .px(layout.medium)
                .center()
                .rounded(999.0)
                .bg(bg)
                .border(1, border)
                .when(!has_text, |c| c.hover(|s| s.bg(colors.hover)))
                .children_with_response(|ui| {
                    let label = ui
                        .text(if has_text { submit_label } else { "跳过" })
                        .text_size(13.0)
                        .text_color(fg);
                    if has_text {
                        label.font_medium();
                    }
                });
            if btn.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if btn.clicked() {
                if has_text {
                    *advance_now = true;
                } else {
                    *dismiss = true;
                }
            }
        });
    ui.local_mut("qcustom-focused", || false, |flag| *flag = focused);
    focused
}

pub fn small_icon_btn(ui: &mut Ui<'_>, key: &str, icon: IconName, enabled: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let hovered = ui.local(("qbtn-hov", key), || false);
    let (_, resp) = ui
        .row()
        .size(20.0, 20.0)
        .center()
        .rounded(6.0)
        .when(enabled, |c| c.hover(|s| s.bg(colors.hover)))
        .children_with_response(|ui| {
            let fg = if !enabled {
                colors.tertiary.alpha(0.4)
            } else if hovered {
                colors.primary
            } else {
                colors.tertiary
            };
            ui.icon(icon).size(14).text_color(fg).passive();
        });
    ui.local_mut(("qbtn-hov", key), || false, |h| *h = resp.hovered());
    if enabled && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    enabled && resp.clicked()
}
