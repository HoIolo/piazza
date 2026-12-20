use cpui::{CursorIcon, Key, Ui};

use super::{
    attachments::{PromptAttachment, format_prompt_attachments},
    state::UiState,
    user_message::UserAction,
};
use crate::skin;

/// Exact React `UserEditForm.tsx`: Codex `y5H2` inline edit card with `取消` / `发送` pills.
pub fn render_edit_form(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    user_index: usize,
    attachments: &[PromptAttachment],
    inner_width: f32,
) -> Option<UserAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let form_w = inner_width.min(560.0).max(200.0);
    let can_send = !state.edit_draft.trim().is_empty() || !attachments.is_empty();
    let escape = ui.take_key(Key::Escape);
    let (mut cancel, mut submit) = (escape, false);
    ui.column()
        .w(form_w)
        .rounded(layout.bubble)
        .bg(colors.bubble)
        .border(1, colors.border_strong)
        .children(|ui| {
            ui.column()
                .w_fill()
                .pt(12.0)
                .px(layout.gutter)
                .pb(layout.small)
                .children(|ui| {
                    let max_height = crate::composer::editor_limit(ui);
                    let ta = ui
                        .textarea(&mut state.edit_draft)
                        .placeholder("编辑消息")
                        .auto_grow(2, max_height, crate::skin_motion::ease)
                        .bare()
                        .submit_on_enter(true)
                        .autofocus()
                        .w_fill()
                        .response();
                    submit |= can_send && ta.submitted();
                });
            ui.row()
                .w_fill()
                .justify_end()
                .gap(6.0)
                .px(layout.medium)
                .pb(layout.medium)
                .children(|ui| {
                    let (_, cbtn) = ui
                        .row()
                        .h(28.0)
                        .px(12.0)
                        .center()
                        .rounded(999.0)
                        .bg(colors.surface)
                        .border(1, colors.border)
                        .hover(|s| s.bg(colors.hover))
                        .children_with_response(|ui| {
                            ui.text("取消")
                                .text_size(13.0)
                                .font_medium()
                                .text_color(colors.primary);
                        });
                    if cbtn.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    cancel |= cbtn.clicked();
                    let send_bg = if can_send {
                        colors.composer_primary
                    } else {
                        colors.composer_primary.alpha(0.45)
                    };
                    let (_, sbtn) = ui
                        .row()
                        .h(28.0)
                        .px(12.0)
                        .center()
                        .rounded(999.0)
                        .bg(send_bg)
                        .children_with_response(|ui| {
                            ui.text("发送")
                                .text_size(13.0)
                                .font_medium()
                                .text_color(colors.composer_primary_text);
                        });
                    if can_send && sbtn.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    submit |= can_send && sbtn.clicked();
                });
        });
    if cancel {
        state.editing_user = None;
        return None;
    }
    if submit {
        let next_prompt = format_prompt_attachments(&state.edit_draft, attachments);
        let raw_text = std::mem::take(&mut state.edit_raw);
        state.editing_user = None;
        return Some(UserAction::EditSubmit {
            user_index,
            raw_text,
            next_prompt,
        });
    }
    None
}
