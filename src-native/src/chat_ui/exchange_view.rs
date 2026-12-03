use std::collections::HashMap;

use cpui::Ui;

use super::{
    assistant::{self, AssistantAction},
    exchange::Exchange,
    file_change_collect::exchange_file_changes,
    motion, process_area,
    state::UiState,
    status_line::{self, StatusProps},
    types::{Message, ToolExec},
    user_message::{self, UserAction},
};
use crate::skin;

pub enum ExchangeAction {
    EditSubmit {
        user_index: usize,
        raw_text: String,
        next_prompt: String,
    },
    ForkTurn(usize),
    OpenReview,
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    ex: &Exchange,
    index: usize,
    is_last: bool,
    tools: &HashMap<String, ToolExec>,
    cwd: &str,
    active: bool,
    compacting: bool,
    paused: bool,
    disabled: bool,
    forkable: bool,
    elapsed_ms: Option<u64>,
    finished_ms: Option<u64>,
    inner_width: f32,
) -> (Option<ExchangeAction>, cpui::Rect) {
    let layout = skin::layout();
    let meta = ex.meta(active, compacting, paused, elapsed_ms, finished_ms);
    let expanded = state.expanded_exchanges.contains(&index);
    let changes = if !active && let Some(fin) = &ex.final_msg {
        let mut msgs: Vec<&Message> = ex.intermediate.iter().collect();
        msgs.push(fin);
        exchange_file_changes(&msgs, tools, cwd)
    } else {
        Vec::new()
    };
    let mut action = None;
    let mb = if is_last { 0.0 } else { layout.thread_inset };
    let (_, section_resp) = ui.column().w_fill().pb(mb).children_with_response(|ui| {
        if let Some(user) = &ex.user
            && let Some(UserAction::EditSubmit {
                user_index,
                raw_text,
                next_prompt,
            }) = motion::rise_in(ui, ("u", index), |ui| {
                user_message::render(
                    ui,
                    state,
                    user,
                    &format!("ex:{index}:u"),
                    ex.user_index,
                    !disabled,
                    inner_width,
                )
            })
        {
            action = Some(ExchangeAction::EditSubmit {
                user_index,
                raw_text,
                next_prompt,
            });
        }
        if meta.show_status
            && status_line::render(
                ui,
                state,
                index,
                &StatusProps {
                    active,
                    compacting,
                    duration_ms: meta.status_duration,
                    responded: meta.responded,
                    expandable: meta.expandable,
                    expanded,
                },
            )
            && !state.expanded_exchanges.remove(&index)
        {
            state.expanded_exchanges.insert(index);
        }
        if meta.has_process {
            ui.reveal(("proc", index), meta.keep_open || expanded, |ui| {
                process_area::render(
                    ui,
                    state,
                    ex,
                    index,
                    tools,
                    active,
                    ex.final_msg.is_some(),
                    inner_width,
                );
            });
        }
        if let Some(fin) = &ex.final_msg {
            let think_active = active && state.live_thinking_active;
            match motion::rise_in(ui, ("a", index), |ui| {
                assistant::render(
                    ui,
                    state,
                    fin,
                    &format!("ex:{index}:f"),
                    index,
                    tools,
                    &changes,
                    active,
                    think_active,
                    active,
                    forkable && ex.user_index.is_some(),
                )
            }) {
                Some(AssistantAction::Fork) => {
                    action = ex.user_index.map(ExchangeAction::ForkTurn);
                }
                Some(AssistantAction::OpenReview) => action = Some(ExchangeAction::OpenReview),
                None => {}
            }
        }
        for (si, steer) in ex.trailing_steers.iter().enumerate() {
            let _ = user_message::render(
                ui,
                state,
                steer,
                &format!("ex:{index}:st:{si}"),
                None,
                false,
                inner_width,
            );
        }
    });
    (action, section_resp.rect())
}
