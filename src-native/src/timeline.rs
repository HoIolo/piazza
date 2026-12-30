use cpui::Ui;

use crate::{
    chat::Chat,
    chat_ui::{
        exchange_rail,
        exchange_view::{self, ExchangeAction},
        rpc, status_line,
    },
    skin,
    timeline_live::{
        FADE_H, render_bottom_fade_in_stack, render_jump_button_in_stack, render_top_fade_in_stack,
    },
};

#[path = "timeline_content.rs"]
mod content;
pub(crate) use content::TimelineContent;

pub enum TimelineOutcome {
    None,
    OpenReview(Option<String>),
    OpenFile(String),
    Swarm(crate::swarm::SwarmUiAction),
}

pub fn ui_in_stage(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    width: f32,
    stage_width: f32,
) -> TimelineOutcome {
    crate::history_images::begin(chat);
    chat.ui.begin_frame();
    chat.ui.cwd = chat.cwd.clone();
    if chat.waker.is_none() {
        chat.waker = Some(ui.waker());
    }
    chat.ui.send_flight.begin_render(ui);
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
    let live_swarm = chat.swarm.view.as_ref();
    let collapsed_swarm_id = chat.swarm.collapsed_card_id.as_deref();
    let any_turn_owns_swarm = exchanges.iter().any(exchange_view::exchange_has_swarm_tool);
    let mut action = None;
    let mut rects = Vec::with_capacity(exchanges.len() - start);
    let smooth_send_scroll = chat.ui.history.smooth_scroll_active(ui);
    let (scroll_resp, srect, rail_state) = ui.key(key, |ui| {
        ui.stack()
            .w(stage_width)
            .h_fill()
            .pt(2.0)
            .overflow_hidden()
            .children(|ui| {
                let (_, resp) = ui
                    .scroll()
                    .when(!smooth_send_scroll, |c| c.stick_to_bottom())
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
                                let owns_swarm = exchange_view::exchange_has_swarm_tool(ex);
                                let revision = (
                                    chat.ui.history_revision,
                                    inner_width.to_bits(),
                                    is_last,
                                    chat.ui.expanded_exchanges.contains(&idx),
                                    owns_swarm,
                                    collapsed_swarm_id.is_some(),
                                );
                                let keep = is_last
                                    || chat.ui.editing_user == Some(idx)
                                    || owns_swarm
                                    || chat.ui.history.is_anchored(idx);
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
                                            live_swarm,
                                            collapsed_swarm_id,
                                            any_turn_owns_swarm,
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
                let srect = ui.scroll_rect(&resp);
                let active_idx = chat.ui.history.update(ui, &resp, start, &rects);
                if srect.w > 0.0 && srect.h > FADE_H * 2.0 {
                    render_top_fade_in_stack(ui, stage_width, colors.stage_bg, &resp);
                    render_bottom_fade_in_stack(ui, stage_width, colors.stage_bg);
                }
                if render_jump_button_in_stack(
                    ui,
                    &resp,
                    busy || compacting,
                    smooth_send_scroll,
                ) {
                    chat.ui.history.follow_bottom();
                }
                let rail_state =
                    exchange_rail::render_ticks_in_stack(ui, &mut chat.ui, exchanges, srect, active_idx);
                (resp, srect, rail_state)
            })
    });
    let remaining_scroll = chat.ui.history.remaining_scroll(ui, &scroll_resp);
    chat.ui.send_flight.render_overlay(ui, remaining_scroll);
    if let Some(jump_idx) =
        exchange_rail::render_preview(ui, &mut chat.ui, exchanges, srect, rail_state)
    {
        chat.ui
            .history
            .jump_to(ui, &scroll_resp, exchanges.len(), jump_idx);
    }
    crate::history_images::end(chat);
    if let Some(rel) = chat.ui.pending_open_file.take() {
        return TimelineOutcome::OpenFile(rel);
    }
    match action {
        Some(ExchangeAction::EditSubmit {
            user_index,
            raw_text,
            next_prompt,
        }) => {
            rpc::edit_and_resend(chat, user_index, &raw_text, next_prompt);
            TimelineOutcome::None
        }
        Some(ExchangeAction::ForkTurn(user_index)) => {
            rpc::fork_from_turn(chat, user_index);
            TimelineOutcome::None
        }
        Some(ExchangeAction::OpenReview(path)) => TimelineOutcome::OpenReview(path),
        Some(ExchangeAction::Swarm(act)) => TimelineOutcome::Swarm(act),
        None => TimelineOutcome::None,
    }
}
