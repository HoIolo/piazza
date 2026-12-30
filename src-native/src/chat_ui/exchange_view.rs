use std::collections::HashMap;

use cpui::Ui;

use super::{
    assistant::{self, AssistantAction},
    exchange::Exchange,
    exchange_tools::segment_view,
    file_change_collect::{FileChange, exchange_file_changes, merge_file_changes},
    motion, process_area,
    state::UiState,
    status_line::{self, StatusProps},
    types::{Message, ToolExec},
    user_message::{self, Placement, UserAction},
};
use crate::{
    skin,
    swarm::{SwarmUiAction, SwarmView},
};

pub enum ExchangeAction {
    EditSubmit {
        user_index: usize,
        raw_text: String,
        next_prompt: String,
    },
    ForkTurn(usize),
    OpenReview(Option<String>),
    Swarm(SwarmUiAction),
}

pub fn exchange_has_swarm_tool(ex: &Exchange) -> bool {
    ex.intermediate
        .iter()
        .chain(ex.final_msg.iter())
        .any(|m| {
            segment_view(m)
                .iter()
                .any(|s| s.kind == "toolCall" && s.name == "swarm_spawn")
        })
}

fn resolve_turn_swarm<'a>(
    ex: &Exchange,
    tools: &'a HashMap<String, ToolExec>,
    live_tools: &'a HashMap<String, ToolExec>,
    live_swarm: Option<&'a SwarmView>,
    is_last: bool,
    any_turn_owns_swarm: bool,
) -> Option<&'a SwarmView> {
    let mut found_spawn = false;
    let mut persisted: Option<&'a SwarmView> = None;
    for msg in ex.intermediate.iter().chain(ex.final_msg.iter()) {
        for seg in segment_view(msg).iter() {
            if seg.kind == "toolCall" && seg.name == "swarm_spawn" {
                found_spawn = true;
                if let Some(exec) = live_tools.get(&seg.id).or_else(|| tools.get(&seg.id))
                    && let Some(snap) = exec.swarm.as_ref()
                {
                    if live_swarm.is_some_and(|lv| lv.id == snap.id) {
                        return live_swarm;
                    }
                    persisted = Some(snap);
                }
            }
        }
    }
    if found_spawn {
        return persisted.or(live_swarm);
    }
    if is_last && !any_turn_owns_swarm {
        return live_swarm;
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    ex: &Exchange,
    index: usize,
    is_last: bool,
    tools: &HashMap<String, ToolExec>,
    live_swarm: Option<&SwarmView>,
    collapsed_swarm_id: Option<&str>,
    any_turn_owns_swarm: bool,
    cwd: &str,
    active: bool,
    compacting: bool,
    paused: bool,
    disabled: bool,
    forkable: bool,
    elapsed_ms: Option<u64>,
    finished_ms: Option<u64>,
    inner_width: f32,
) -> Option<ExchangeAction> {
    let layout = skin::layout();
    let meta = ex.meta(active, compacting, paused, elapsed_ms, finished_ms);
    let expanded = state.expanded_exchanges.contains(&index);
    let tool_changes: &[FileChange] = if !active && let Some(fin) = &ex.final_msg {
        ex.changes.get_or_init(|| {
            let mut msgs: Vec<&Message> = ex.intermediate.iter().collect();
            msgs.push(fin);
            exchange_file_changes(&msgs, tools, cwd)
        })
    } else {
        &[]
    };
    let turn_git = if !active && ex.final_msg.is_some() {
        state.turn_changes_for(ex.user.as_ref().and_then(|u| u.timestamp))
    } else {
        &[]
    };
    let merged_changes: std::borrow::Cow<'_, [FileChange]> = if turn_git.is_empty() {
        std::borrow::Cow::Borrowed(tool_changes)
    } else {
        std::borrow::Cow::Owned(merge_file_changes(tool_changes.to_vec(), turn_git))
    };
    let changes: &[FileChange] = &merged_changes;
    let mut action = None;
    let mb = if is_last { 0.0 } else { layout.thread_inset };
    ui.column().w_fill().pb(mb).children(|ui| {
        if let Some(user) = &ex.user {
            let prompt_flying = state.send_flight.matches_prompt(is_last, user);
            if let Some(UserAction::EditSubmit {
                user_index,
                raw_text,
                next_prompt,
            }) = motion::rise_in_when(ui, "u", !prompt_flying, |ui| {
                user_message::render(
                    ui,
                    state,
                    user,
                    &format!("ex:{index}:u"),
                    Placement::Prompt(ex.user_index, !disabled),
                    inner_width,
                    prompt_flying,
                )
            }) {
                action = Some(ExchangeAction::EditSubmit {
                    user_index,
                    raw_text,
                    next_prompt,
                });
            }
        }
        if meta.show_status {
            let reveal = state.send_flight.status_reveal(is_last);
            let toggled = ui
                .column()
                .w_fill()
                .when(reveal < 0.995, |c| {
                    c.opacity(reveal).offset(0.0, 5.0 * (1.0 - reveal))
                })
                .children(|ui| {
                    status_line::render(
                        ui,
                        state,
                        index,
                        &StatusProps {
                            active,
                            duration_ms: meta.status_duration,
                            responded: meta.responded,
                            expandable: meta.expandable,
                            expanded,
                            live_tps: active
                                .then(|| state.live_speed.current_tps())
                                .flatten(),
                        },
                    )
                });
            if toggled && !state.expanded_exchanges.remove(&index) {
                state.expanded_exchanges.insert(index);
            }
        }
        let live_tools = state.live_tools.clone();
        let swarm_view = resolve_turn_swarm(
            ex,
            tools,
            &live_tools,
            live_swarm,
            is_last,
            any_turn_owns_swarm,
        );
        let has_final_body = ex
            .final_msg
            .as_ref()
            .is_some_and(|m| !active || assistant::has_process_body(m));
        if meta.has_process {
            ui.reveal(("proc", index), meta.keep_open || expanded, |ui| {
                process_area::render(
                    ui,
                    state,
                    ex,
                    index,
                    is_last && ex.trailing_steers.is_empty(),
                    tools,
                    active,
                    swarm_view.is_some() || has_final_body,
                    inner_width,
                );
            });
        }
        if let Some(swarm_view) = swarm_view {
            let collapsed = collapsed_swarm_id == Some(swarm_view.id.as_str());
            let pb = if has_final_body || !ex.trailing_steers.is_empty() {
                layout.message_gap
            } else {
                0.0
            };
            let swarm_act = ui.column().w_fill().pb(pb).children(|ui| {
                crate::swarm::turn_card::render(ui, swarm_view, collapsed)
            });
            if let Some(swarm_act) = swarm_act {
                action = Some(ExchangeAction::Swarm(swarm_act));
            }
        }
        if let Some(fin) = &ex.final_msg {
            let turn_metrics = (!active)
                .then(|| super::token_metrics::TurnTokenSummary::summarize_exchange(ex, &state.round_timings))
                .flatten();
            match motion::rise_in(ui, "a", |ui| {
                assistant::render(
                    ui,
                    state,
                    fin,
                    &ex.intermediate,
                    &format!("ex:{index}:f"),
                    index,
                    tools,
                    changes,
                    active,
                    active,
                    forkable && ex.user_index.is_some(),
                    turn_metrics.as_ref(),
                    inner_width,
                )
            }) {
                Some(AssistantAction::Fork) => {
                    action = ex.user_index.map(ExchangeAction::ForkTurn);
                }
                Some(AssistantAction::OpenReview(path)) => {
                    action = Some(ExchangeAction::OpenReview(path));
                }
                None => {}
            }
        }
        let last_steer = ex.trailing_steers.len().saturating_sub(1);
        for (si, steer) in ex.trailing_steers.iter().enumerate() {
            let after_output = si == 0 && (meta.show_status || ex.final_msg.is_some());
            let steer_flying = state.send_flight.matches_steer(is_last, si == last_steer, steer);
            let _ = motion::rise_in_when(ui, ("st", si), !steer_flying, |ui| {
                user_message::render(
                    ui,
                    state,
                    steer,
                    &format!("ex:{index}:st:{si}"),
                    Placement::Trailing(after_output),
                    inner_width,
                    steer_flying,
                )
            });
        }
    });
    action
}
