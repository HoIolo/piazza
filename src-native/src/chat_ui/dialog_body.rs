use cpui::{CursorIcon, IconName, Ui};

use crate::{chat::Chat, form_controls, protocol::Answer, skin};

pub fn render_method(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    method: &str,
    options: &[String],
    placeholder: &str,
) -> Option<Answer> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut answer = None;
    match method {
        "select" => {
            for (idx, opt) in options.iter().enumerate() {
                let (_, row) = ui
                    .row()
                    .w_fill()
                    .p(layout.medium)
                    .gap(layout.medium)
                    .items_center()
                    .rounded(layout.item_radius)
                    .hover(|s| s.bg(colors.hover))
                    .children_with_response(|ui| {
                        ui.row()
                            .size(26.0, 26.0)
                            .center()
                            .rounded(13.0)
                            .bg(colors.hover)
                            .children(|ui| {
                                ui.text((idx + 1).to_string())
                                    .text_size(13.0)
                                    .text_color(colors.secondary);
                            });
                        ui.text(opt)
                            .text_size(14.0)
                            .text_color(colors.primary)
                            .w_fill();
                        ui.icon(IconName::ChevronRight)
                            .size(16)
                            .text_color(colors.tertiary)
                            .passive();
                    });
                if row.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if row.clicked() {
                    answer = Some(Answer::Value(opt.clone()));
                }
            }
        }
        "confirm" => {
            ui.row().gap(layout.small).items_center().children(|ui| {
                if pill_btn(ui, "确认", true, true) {
                    answer = Some(Answer::Confirm(true));
                }
                if pill_btn(ui, "取消", false, true) {
                    answer = Some(Answer::Confirm(false));
                }
            });
        }
        _ => {
            let submitted = if method == "editor" {
                form_controls::textarea(ui, &mut chat.request_text)
                    .rows(5)
                    .autofocus()
                    .show();
                false
            } else {
                form_controls::text_input(ui, &mut chat.request_text)
                    .placeholder(placeholder)
                    .autofocus()
                    .show()
                    .submitted()
            };
            let can = !chat.request_text.trim().is_empty();
            ui.row()
                .w_fill()
                .pt(layout.small)
                .justify_end()
                .children(|ui| {
                    if (pill_btn(ui, "提交", true, can) || submitted) && can {
                        answer = Some(Answer::Value(chat.request_text.clone()));
                    }
                });
        }
    }
    answer
}

fn pill_btn(ui: &mut Ui<'_>, label: &str, primary: bool, enabled: bool) -> bool {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let (bg, fg, border) = if primary {
        let b = if enabled {
            colors.send_btn
        } else {
            colors.send_btn_disabled
        };
        (b, colors.text_on_dark, b)
    } else {
        (colors.surface, colors.primary, colors.border)
    };
    let (_, btn) = ui
        .row()
        .h(30.0)
        .px(layout.gutter)
        .center()
        .rounded(layout.item_radius)
        .bg(bg)
        .border(1, border)
        .when(!primary && enabled, |c| c.hover(|s| s.bg(colors.hover)))
        .children_with_response(|ui| {
            ui.text(label).text_size(13.0).font_medium().text_color(fg);
        });
    if enabled && btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    enabled && btn.clicked()
}
