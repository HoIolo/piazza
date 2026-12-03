use cpui::{Color, Key, Shortcut, Ui};

use crate::{
    chat::Chat, composer_mentions, composer_slash, composer_toolbar, composer_trust,
    sessions::ProjectGroup, skin,
};

#[derive(Default)]
pub struct Outcome {
    pub trust: Option<&'static str>,
    pub new_session: bool,
}

pub fn ui(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    width: f32,
    project_trust: &str,
    projects: &[ProjectGroup],
    slot: u64,
) -> Outcome {
    let (layout, dark) = (skin::layout(), ui.theme().is_dark());
    let palette = skin::palette(dark);
    let busy = chat.busy();
    let has_text = !chat.draft.trim().is_empty() || chat.images.has_images();
    let slash_q = composer_slash::sync_open(chat, busy);
    let mention_inline = !chat.attach_open
        && !busy
        && chat.mention_dismissed.as_deref() != Some(chat.draft.as_str())
        && composer_mentions::mention_query(&chat.draft).is_some();
    let mut slash_pick = None;
    if chat.attach_open && ui.take_key(Key::Escape) {
        chat.attach_open = false;
    } else if let Some(q) = &slash_q {
        slash_pick = composer_slash::handle_keys(chat, ui, q);
    } else if mention_inline && ui.take_key(Key::Escape) {
        chat.mention_dismissed = Some(chat.draft.clone());
    }
    let panel_open = chat.attach_open || slash_q.is_some() || mention_inline;
    let stop_armed = !panel_open && composer_trust::update_stop_arm(chat, ui, busy);
    let can_send = chat.connected
        && chat.model.is_some()
        && has_text
        && !chat.images.loading()
        && !chat.loading_history;
    let file_key = ("chat-images", slot, chat.cwd.clone(), chat.session.clone());
    let side_chat = chat.is_ephemeral();
    let placeholder = match (side_chat, chat.messages.is_empty() && !busy) {
        (true, _) => "和 Piazza 聊点别的",
        (false, true) => "想让 Piazza 做什么？",
        (false, false) => "和 Piazza 说点什么",
    };
    let max_lines = ((ui.window_size().1 * 0.25) / 20.0).floor().max(4.0) as usize;
    let rows = chat.draft.lines().count().max(1).clamp(2, max_lines);
    let rim =
        Color::hex(if dark { 0xffffff } else { 0x000000 }).alpha(if dark { 0.14 } else { 0.06 });
    let (mut outcome, mut submitted) = (Outcome::default(), false);
    let (mut box_rect, mut ta_resp) = (cpui::Rect::new(0.0, 0.0, 0.0, 0.0), None);
    ui.column()
        .w(width)
        .pb(if side_chat { 0.0 } else { layout.gutter })
        .gap(layout.small)
        .children(|ui| {
            let (_, resp) = ui
                .column()
                .w_fill()
                .gap(0.0)
                .rounded(layout.input)
                .border(1, rim)
                .bg(palette.input)
                .when(!dark, |c| c.shadow_md())
                .children_with_response(|ui| {
                    ui.key("composer-images", |ui| {
                        chat.images.poll_and_tray(ui, &file_key, busy);
                    });
                    ui.key("composer-draft", |ui| {
                        ui.row()
                            .w_fill()
                            .pt(14.0)
                            .pb(layout.small)
                            .px(layout.gutter)
                            .children(|ui| {
                                let before = chat.draft.clone();
                                let ta = ui
                                    .textarea(&mut chat.draft)
                                    .multiline(rows as u32)
                                    .bare()
                                    .submit_on_enter(slash_q.is_none())
                                    .placeholder(placeholder)
                                    .w_fill()
                                    .response();
                                chat.images.handle_paste(
                                    ui,
                                    busy,
                                    ta.focused(),
                                    &mut chat.draft,
                                    before,
                                );
                                submitted = ta.submitted();
                                ta_resp = Some(ta);
                            });
                    });
                    outcome.trust = composer_toolbar::toolbar(
                        chat,
                        ui,
                        project_trust,
                        width,
                        can_send,
                        has_text,
                        stop_armed,
                    );
                });
            box_rect = resp.rect();
        });
    let slash_active = slash_q.as_deref().filter(|_| slash_pick.is_none());
    if let Some(pick) = composer_slash::slash_popup(chat, ui, box_rect, slash_active) {
        slash_pick = Some(pick);
    }
    if slash_active.is_none() {
        composer_mentions::popup(chat, ui, box_rect, projects, &file_key, busy);
    }
    if let Some(pick) = slash_pick {
        composer_slash::apply_pick(chat, pick, &mut outcome);
    }
    if std::mem::take(&mut chat.focus_draft_end)
        && let Some(ta) = &ta_resp
    {
        ui.focus_input_end(ta, chat.draft.len());
    }
    let cmd_enter = ui.shortcut_pressed(Shortcut::command(Key::Enter));
    if can_send && (submitted || cmd_enter) {
        chat.attach_open = false;
        if busy {
            chat.steer(if cmd_enter { "followUp" } else { "steer" });
        } else {
            chat.submit();
        }
    }
    if let Some(level) = outcome.trust {
        composer_trust::save(level);
    }
    outcome
}
