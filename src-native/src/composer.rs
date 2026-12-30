use cpui::{Color, Key, Shortcut, Ui};

use crate::{
    chat::Chat, composer_mentions, composer_session_refs, composer_slash, composer_toolbar,
    composer_trust, sessions::ProjectGroup, skin, welcome::pet,
};

#[derive(Default)]
pub struct Outcome {
    pub trust: Option<&'static str>,
    pub new_session: bool,
}

pub(crate) fn editor_limit(ui: &Ui<'_>) -> f32 {
    ui.window_size().1 * 0.25
}

pub fn ui(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    width: f32,
    project_trust: &str,
    projects: &[ProjectGroup],
    slot: u64,
    pet_visible: bool,
) -> Outcome {
    let (layout, dark) = (skin::layout(), ui.theme().is_dark());
    let palette = skin::palette(dark);
    let busy = chat.busy();
    let has_text =
        !chat.draft.trim().is_empty() || chat.images.has_images() || !chat.session_refs.is_empty();
    let slash_q = composer_slash::sync_open(chat, busy);
    let mention_inline = composer_mentions::active_inline_query(chat).is_some();
    let mut slash_pick = None;
    let mut mention_pick = None;
    if chat.attach_open && ui.take_key(Key::Escape) {
        chat.attach_open = false;
    } else if chat.attach_open {
        mention_pick = composer_mentions::handle_keys(chat, ui, projects, busy);
    } else if let Some(q) = &slash_q {
        slash_pick = composer_slash::handle_keys(chat, ui, q);
    } else if mention_inline {
        mention_pick = composer_mentions::handle_keys(chat, ui, projects, busy);
    }
    let mention_has_items =
        mention_inline && !composer_mentions::is_inline_empty(chat, projects, busy);
    let panel_open = chat.attach_open || slash_q.is_some() || mention_has_items;
    let stop_armed = !panel_open && composer_trust::update_stop_arm(chat, ui, busy);
    let can_send = has_text && chat.composer_ready();
    let file_key = (
        "chat-images",
        slot,
        chat.cwd.clone(),
        chat.session_file.clone().or_else(|| chat.session.clone()),
    );
    let side_chat = chat.is_ephemeral();
    let placeholder = if chat.ui.send_flight.composer_hides_placeholder() {
        ""
    } else {
        match (side_chat, chat.messages.is_empty() && !busy) {
            (true, _) => "和 Piazza 聊点别的",
            (false, true) => "想让 Piazza 做什么？",
            (false, false) => "和 Piazza 说点什么",
        }
    };
    let max_height = editor_limit(ui);
    let rim =
        Color::hex(if dark { 0xffffff } else { 0x000000 }).alpha(if dark { 0.14 } else { 0.06 });
    let (mut outcome, mut submitted) = (Outcome::default(), false);
    let (mut box_rect, mut ta_resp) = (cpui::Rect::new(0.0, 0.0, 0.0, 0.0), None);
    ui.column()
        .w(width)
        .pb(if side_chat { 0.0 } else { layout.gutter })
        .gap(0.0)
        .children(|ui| {
            crate::chat_ui::live_steer::render_follow_up_queue(ui, &chat.ui.follow_up_queue);
            if !side_chat
                && let Some((target, _)) = chat.swarm.parse_direct_mention_prefix(&chat.draft)
            {
                let mut clear_prefix = false;
                ui.row()
                    .w_fill()
                    .pb(6.0)
                    .children(|ui| {
                        ui.row()
                            .w_fill()
                            .px(12.0)
                            .py(6.0)
                            .gap(8.0)
                            .items_center()
                            .rounded(layout.item_radius)
                            .bg(palette.context_bar)
                            .border(1, palette.border_subtle)
                            .children(|ui| {
                                ui.text(format!("直发留言板并唤醒 @{target}（不打断蜂后主线）"))
                                    .text_size(11.5)
                                    .text_color(palette.secondary)
                                    .truncate()
                                    .w_fill();
                                let (_, cancel) = ui
                                    .row()
                                    .px(6.0)
                                    .py(2.0)
                                    .rounded(5.0)
                                    .hover(|s| s.bg(palette.hover))
                                    .children_with_response(|ui| {
                                        ui.text("改为发给蜂后")
                                            .text_size(11.5)
                                            .text_color(palette.tertiary)
                                            .no_shrink();
                                    });
                                if cancel.hovered() {
                                    ui.set_cursor(cpui::CursorIcon::Pointer);
                                }
                                if cancel.clicked() {
                                    clear_prefix = true;
                                }
                            });
                    });
                if clear_prefix {
                    chat.draft = chat.swarm.strip_direct_mention_prefix(&chat.draft);
                    chat.focus_draft_end = true;
                }
            }
            let (_, resp) = ui
                .column()
                .w_fill()
                .gap(0.0)
                .rounded(layout.input)
                .border(1, rim)
                .bg(palette.input)
                .when(!dark, |c| c.shadow_md())
                .children_with_response(|ui| {
                    let rim = (!side_chat).then(|| pet::anchor(ui));
                    let has_images = chat.images.has_images() || chat.images.loading();
                    ui.key("composer-images", |ui| {
                        chat.images.poll_and_tray(ui, &file_key, busy);
                    });
                    ui.key("composer-session-refs", |ui| {
                        composer_session_refs::render_tray(
                            ui,
                            &mut chat.session_refs,
                            &chat.cwd,
                            has_images,
                        );
                    });
                    let has_refs = !chat.session_refs.is_empty();
                    ui.key("composer-draft", |ui| {
                        let (_, draft_row) = ui
                            .row()
                            .w_fill()
                            .pt(if has_refs { 8.0 } else { 14.0 })
                            .pb(layout.small)
                            .px(layout.gutter)
                            .children_with_response(|ui| {
                                let before = chat.draft.clone();
                                let ta = ui
                                    .textarea(&mut chat.draft)
                                    .auto_grow(2, max_height, crate::skin_motion::ease)
                                    .bare()
                                    .submit_on_enter(
                                        slash_q.is_none() && !mention_has_items && !chat.attach_open,
                                    )
                                    .placeholder(placeholder)
                                    .w_fill()
                                    .response();
                                chat.images.handle_paste(
                                    ui,
                                    busy,
                                    ta.focused(),
                                    ta.pasted(),
                                    &mut chat.draft,
                                    before.clone(),
                                );
                                if chat.draft != before {
                                    chat.touch_activity();
                                    chat.prewarm_if_sleeping();
                                }
                                if ta.clicked() || chat.attach_open || chat.images.loading() {
                                    chat.prewarm_if_sleeping();
                                }
                                submitted = ta.submitted();
                                chat.ui.send_flight.record_textarea(ta.rect());
                                ta_resp = Some(ta);
                            });
                        if draft_row.secondary_clicked()
                            && let Some(ta) = &ta_resp
                            && !ta.secondary_clicked()
                        {
                            ui.open_context_menu(ta);
                        }
                    });
                    if let (Some(rim), Some(ta)) = (rim, &ta_resp) {
                        pet::show(ui, chat, rim, ta, pet_visible && !panel_open);
                    }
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
            if let Some(ta) = &ta_resp {
                chat.ui.send_flight.record_origin(ta.rect(), box_rect);
            }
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
    if let Some((start, selection)) = mention_pick {
        composer_mentions::apply_selection(chat, start, selection);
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
            if !cmd_enter && let Some(ta) = &ta_resp {
                chat.ui.send_flight.arm_from_composer(ta.rect(), box_rect);
            }
            chat.steer(if cmd_enter { "follow_up" } else { "steer" });
        } else {
            if let Some(ta) = &ta_resp {
                chat.ui.send_flight.arm_from_composer(ta.rect(), box_rect);
            }
            chat.submit();
        }
    }
    if let Some(level) = outcome.trust {
        composer_trust::save(level);
    }
    outcome
}
