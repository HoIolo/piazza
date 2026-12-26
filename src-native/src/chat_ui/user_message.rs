use cpui::{IconName, Ui};

use super::{
    attachments::{render_files, split_prompt_attachments},
    format::format_timestamp,
    message_images::{self, icon_btn},
    state::UiState,
    types::Message,
    user_edit::render_edit_form,
};
use crate::skin;

pub enum UserAction {
    EditSubmit {
        user_index: usize,
        raw_text: String,
        next_prompt: String,
    },
}

pub enum Placement {
    Prompt(Option<usize>, bool),
    InProcess,
    Trailing(bool),
}

/// Exact React `UserMessage.tsx`: 70% right bubble, attachment cards, hover actions & inline edit.
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    msg: &Message,
    row_key: &str,
    placement: Placement,
    inner_width: f32,
    flight_target: bool,
) -> Option<UserAction> {
    let layout = skin::layout();
    let gap = layout.message_gap;
    // The process column owns both gaps. Between consecutive steers the previous bubble owns one.
    let (user_index, editable, top, bottom) = match placement {
        Placement::Prompt(index, editable) => (index, editable, 0.0, gap),
        Placement::InProcess => (None, false, 0.0, 0.0),
        Placement::Trailing(true) => (None, false, gap, gap),
        Placement::Trailing(false) => (None, false, 0.0, gap),
    };
    let colors = skin::palette(ui.theme().is_dark());
    let (text, attachments) = split_prompt_attachments(&msg.text);
    let edit_index = user_index.filter(|_| editable && !msg.text.trim().is_empty());
    let editing = user_index.is_some() && state.editing_user == user_index;
    let hidden_by_flight = flight_target && !editing;
    let hover_key = format!("user:{row_key}");
    let hovered = !hidden_by_flight && state.is_hovered(&hover_key);
    let action_opacity = if hidden_by_flight {
        0.0
    } else {
        ui.animate(("user-act", row_key), if hovered { 1.0 } else { 0.0 })
    };
    let mut outcome = None;
    let mut bubble_rect = cpui::Rect::new(0.0, 0.0, 0.0, 0.0);
    let mut content_rect = cpui::Rect::new(0.0, 0.0, 0.0, 0.0);
    let (_, row_resp) = ui
        .column()
        .w_fill()
        .items_end()
        .gap(layout.tiny)
        .pt(top)
        .pb(bottom)
        .children_with_response(|ui| {
            let content_max = (inner_width * 0.70).max(120.0);
            let (_, content_resp) = ui
                .column()
                .max_w(if editing {
                    inner_width.min(560.0)
                } else {
                    content_max
                })
                .items_end()
                .gap(layout.small)
                .when(hidden_by_flight, |c| c.opacity(0.0))
                .children_with_response(|ui| {
                    message_images::render(ui, &msg.images);
                    render_files(ui, &attachments);
                    if editing {
                        outcome = render_edit_form(
                            ui,
                            state,
                            user_index.unwrap_or(0),
                            &attachments,
                            inner_width,
                        );
                    } else if !text.is_empty() {
                        let (_, b_resp) = ui
                            .column()
                            .max_w(content_max)
                            .px(16.0)
                            .py(10.0)
                            .rounded(layout.bubble)
                            .bg(colors.bubble)
                            .children_with_response(|ui| {
                                let body = ui.theme().font_size;
                                let (ink, _, _) =
                                    crate::markdown_blocks::reading_ink(ui.theme().is_dark());
                                ui.text(&text)
                                    .text_size(body)
                                    .line_height(1.55)
                                    .text_color(ink)
                                    .selectable();
                            });
                        bubble_rect = b_resp.rect();
                    }
                });
            content_rect = content_resp.rect();
            if !editing && (edit_index.is_some() || !text.is_empty() || !msg.images.is_empty()) {
                render_actions(ui, state, row_key, msg, edit_index, &text, action_opacity);
            }
        });
    if hidden_by_flight {
        state
            .send_flight
            .record_target(content_rect, bubble_rect, inner_width);
    }
    state.track_hover(ui, row_resp.rect(), hover_key);
    outcome
}

fn render_actions(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    row_key: &str,
    msg: &Message,
    edit_index: Option<usize>,
    text: &str,
    opacity: f32,
) {
    let colors = skin::palette(ui.theme().is_dark());
    let copy_id = format!("ucopy:{row_key}");
    let copied = state.is_copied(&copy_id);
    ui.row()
        .gap(skin::layout().small)
        .px(skin::layout().tiny)
        .items_center()
        .opacity(opacity)
        .children(|ui| {
            if let Some(ts) = msg.timestamp.filter(|&t| t > 0) {
                ui.text(format_timestamp(ts))
                    .text_size(12.0)
                    .text_color(colors.tertiary);
            }
            if edit_index.is_some() && icon_btn(ui, IconName::Edit, 13.0) {
                (state.editing_user, state.edit_draft, state.edit_raw) =
                    (edit_index, text.to_owned(), msg.text.clone());
            }
            if !text.is_empty()
                && icon_btn(
                    ui,
                    if copied {
                        IconName::Check
                    } else {
                        IconName::Copy
                    },
                    14.0,
                )
            {
                ui.copy_text(text);
                state.mark_copied(copy_id);
            }
        });
}
