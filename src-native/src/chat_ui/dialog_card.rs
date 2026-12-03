use cpui::{CursorIcon, IconName, Ui};

use super::{dialog_body::render_method, questionnaire, questionnaire_parse::parse_questionnaire};
use crate::{chat::Chat, protocol::Answer, skin};

/// Exact React `DialogCard.tsx`: inline card docked above `Composer` (`.dialogSlot`).
pub fn render_inline(chat: &mut Chat, ui: &mut Ui<'_>, body_width: f32) {
    let Some(req) = chat.requests.front() else {
        return;
    };
    let (req_id, method, title, message, options, placeholder) = (
        req.id.clone(),
        req.method.clone(),
        req.title.clone(),
        req.message.clone(),
        req.options.clone(),
        req.placeholder.clone(),
    );
    let max_h = (ui.window_size().1 * 0.55).max(180.0);
    let mut answer = None;
    ui.column().w(body_width).children(|ui| {
        super::motion::rise_in(ui, ("dlg", req_id.as_str()), |ui| {
            ui.scroll().w_fill().max_h(max_h).children(|ui| {
                if method == "select"
                    && let Some(questions) = parse_questionnaire(&title)
                {
                    answer = questionnaire::render(ui, &mut chat.ui, &req_id, &questions);
                    return;
                }
                answer = render_basic(chat, ui, &method, &title, &message, &options, &placeholder);
            });
        });
    });
    if let Some(ans) = answer {
        chat.answer(ans);
    }
}

fn render_basic(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    method: &str,
    title: &str,
    message: &str,
    options: &[String],
    placeholder: &str,
) -> Option<Answer> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let heading = if title.is_empty() {
        "需要你的输入"
    } else {
        title
    };
    let mut answer = None;
    ui.column().w_fill().pb(layout.medium).children(|ui| {
        ui.column()
            .w_fill()
            .p(layout.gutter)
            .rounded(layout.card)
            .border(1, colors.border_subtle)
            .bg(colors.surface)
            .shadow(30, 10, colors.popover_shadow)
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .pb(layout.medium)
                    .gap(layout.medium)
                    .items_center()
                    .children(|ui| {
                        ui.icon(IconName::Check)
                            .size(16)
                            .text_color(colors.blue_link)
                            .passive();
                        ui.text(heading)
                            .text_size(14.0)
                            .font_semibold()
                            .text_color(colors.primary)
                            .w_fill();
                        let (_, close) = ui
                            .row()
                            .size(26.0, 26.0)
                            .center()
                            .rounded(layout.item_radius)
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                ui.icon(IconName::Close)
                                    .size(16)
                                    .text_color(colors.secondary)
                                    .passive();
                            });
                        if close.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if close.clicked() {
                            answer = Some(Answer::Cancel);
                        }
                    });
                if !message.is_empty() {
                    ui.row().w_fill().pb(layout.medium).children(|ui| {
                        ui.text(message)
                            .text_size(13.0)
                            .text_color(colors.secondary)
                            .w_fill();
                    });
                }
                if answer.is_none() {
                    answer = render_method(chat, ui, method, options, placeholder);
                }
            });
    });
    answer
}
