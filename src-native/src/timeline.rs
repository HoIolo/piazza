use cpui::Ui;

use crate::{
    chat::Chat,
    chat_ui::{
        exchange_rail,
        exchange_view::{self, ExchangeAction},
        rpc, status_line,
    },
    skin,
    timeline_live::{FADE_H, render_bottom_fade, render_jump_button, render_top_fade},
};

#[path = "timeline_content.rs"]
mod content;
pub(crate) use content::TimelineContent;

pub fn ui_in_stage(chat: &mut Chat, ui: &mut Ui<'_>, width: f32, stage_width: f32) -> bool {
    crate::history_images::begin(chat);
    chat.ui.begin_frame();
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let inner_width = (width - layout.gutter * 2.0).max(0.0);
    TimelineContent::sync(chat);
    let content = chat.timeline_content.as_ref().unwrap();
    let (exchanges, tools) = (&content.exchanges, &content.tools);
    let key = (
        &chat.cwd,
        chat.session_file.as_deref().or(chat.session.as_deref()),
    );
    let start = chat.ui.history.start(exchanges.len());
    let (busy, compacting, paused) = (chat.busy(), chat.ui.compacting, chat.ui.paused);
    let (elapsed_ms, finished_ms) = (chat.ui.elapsed_ms(), chat.ui.last_turn_duration_ms);
    let (cwd, forkable) = (chat.cwd.clone(), !chat.is_ephemeral());
    let mut action = None;
    let mut rects = Vec::with_capacity(exchanges.len() - start);
    let scroll_resp = ui.key(key, |ui| {
        ui.column()
            .w(stage_width)
            .h_fill()
            .pt(2.0)
            .overflow_hidden()
            .children(|ui| {
                let (_, resp) = ui
                    .scroll()
                    .stick_to_bottom()
                    .w(stage_width)
                    .h_fill()
                    .items_center()
                    .pt((layout.thread_inset - 2.0).max(0.0))
                    .pb(FADE_H + layout.gutter)
                    .children_with_response(|ui| {
                        ui.column().w(width).px(layout.gutter).children(|ui| {
                            let last = exchanges.len().saturating_sub(1);
                            for (idx, ex) in exchanges.iter().enumerate().skip(start) {
                                let is_last = idx == last;
                                let revision = (
                                    chat.ui.history_revision,
                                    inner_width.to_bits(),
                                    is_last,
                                    chat.ui.expanded_exchanges.contains(&idx),
                                );
                                let keep = is_last || chat.ui.editing_user == Some(idx);
                                // A turn keeps its entrance animation when the complete
                                // history replaces the tail and its ordinal changes.
                                let stamp = ex.user.as_ref().and_then(|m| m.timestamp);
                                let unique = stamp.filter(|t| {
                                    idx == 0
                                        || exchanges[idx - 1].user.as_ref().and_then(|m| m.timestamp)
                                            != Some(*t)
                                });
                                let row = (unique, if unique.is_none() { idx } else { 0 });
                                let (act, rect) = ui.key(row, |ui| {
                                    ui.measured_row(revision, keep, |ui| {
                                        exchange_view::render(
                                            ui,
                                            &mut chat.ui,
                                            ex,
                                            idx,
                                            is_last,
                                            tools,
                                            &cwd,
                                            busy && is_last,
                                            compacting && is_last,
                                            paused && is_last,
                                            busy || compacting || chat.loading_history,
                                            forkable,
                                            if is_last { elapsed_ms } else { None },
                                            if !busy && is_last { finished_ms } else { None },
                                            inner_width,
                                        )
                                    })
                                });
                                rects.push(rect);
                                if let Some(Some(act)) = act {
                                    action = Some(act);
                                }
                            }
                            status_line::compaction(ui, compacting, !exchanges.is_empty());
                        });
                    });
                resp
            })
    });
    let srect = ui.scroll_rect(&scroll_resp);
    let active_idx = chat.ui.history.update(ui, &scroll_resp, start, &rects);
    if srect.w > 0.0 && srect.h > FADE_H * 2.0 {
        ui.key(key, |ui| {
            render_top_fade(ui, srect, colors.canvas, &scroll_resp);
        });
        render_bottom_fade(ui, srect, colors.canvas);
    }
    if render_jump_button(ui, srect, &scroll_resp, busy || compacting) {
        chat.ui.history.follow_bottom();
    }
    if let Some(jump_idx) = exchange_rail::render(ui, &mut chat.ui, exchanges, srect, active_idx) {
        chat.ui
            .history
            .jump_to(ui, &scroll_resp, exchanges.len(), jump_idx);
    }
    crate::history_images::end(chat);
    match action {
        Some(ExchangeAction::EditSubmit {
            user_index,
            raw_text,
            next_prompt,
        }) => {
            rpc::edit_and_resend(chat, user_index, &raw_text, next_prompt);
            false
        }
        Some(ExchangeAction::ForkTurn(user_index)) => {
            rpc::fork_from_turn(chat, user_index);
            false
        }
        Some(ExchangeAction::OpenReview) => true,
        None => false,
    }
}
