use cpui::{CursorIcon, IconName, Ui};

use super::{
    attachments::{render_files, split_prompt_attachments},
    format::format_timestamp,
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

/// Exact React `UserMessage.tsx`: 70% right bubble, attachment cards, hover actions & inline edit.
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    msg: &Message,
    row_key: &str,
    user_index: Option<usize>,
    editable: bool,
    inner_width: f32,
) -> Option<UserAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let (text, attachments) = split_prompt_attachments(&msg.text);
    let can_edit = editable && user_index.is_some() && !msg.text.trim().is_empty();
    let editing = user_index.is_some() && state.editing_user == user_index;
    let hover_key = format!("user:{row_key}");
    let hovered = state.is_hovered(&hover_key);
    let action_opacity = ui.animate(("user-act", row_key), if hovered { 1.0 } else { 0.0 });
    let mut outcome = None;
    let (_, row_resp) = ui
        .column()
        .w_fill()
        .items_end()
        .gap(layout.tiny)
        .pb(layout.message_gap)
        .children_with_response(|ui| {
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
                ui.column()
                    .max_w((inner_width * 0.70).max(120.0))
                    .px(layout.gutter)
                    .py(10.0)
                    .rounded(layout.bubble)
                    .bg(colors.bubble)
                    .children(|ui| {
                        ui.text(&text)
                            .text_size(14.0)
                            .text_color(colors.primary)
                            .selectable();
                    });
            }
            if !editing && (can_edit || !text.is_empty()) {
                render_actions(
                    ui,
                    state,
                    row_key,
                    msg.timestamp,
                    can_edit,
                    user_index,
                    &text,
                    &msg.text,
                    action_opacity,
                );
            }
        });
    state.track_hover(ui, row_resp.rect(), hover_key);
    outcome
}

#[allow(clippy::too_many_arguments)]
fn render_actions(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    row_key: &str,
    timestamp: Option<u64>,
    can_edit: bool,
    user_index: Option<usize>,
    text: &str,
    raw_text: &str,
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
            if let Some(ts) = timestamp.filter(|&t| t > 0) {
                ui.text(format_timestamp(ts))
                    .text_size(12.0)
                    .text_color(colors.tertiary);
            }
            if can_edit && icon_btn(ui, IconName::Edit, 13.0) {
                state.editing_user = user_index;
                state.edit_draft = text.to_owned();
                state.edit_raw = raw_text.to_owned();
            }
            if !text.is_empty() {
                let icon = if copied {
                    IconName::Check
                } else {
                    IconName::Copy
                };
                if icon_btn(ui, icon, 14.0) {
                    ui.copy_text(text);
                    state.mark_copied(copy_id);
                }
            }
        });
}

fn icon_btn(ui: &mut Ui<'_>, icon: IconName, size: f32) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .size(24.0, 24.0)
        .center()
        .rounded(6.0)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(icon)
                .size(size)
                .text_color(colors.tertiary)
                .passive();
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}
