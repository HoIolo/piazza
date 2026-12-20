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
    user_message::{self, Placement, UserAction},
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
) -> Option<ExchangeAction> {
    let layout = skin::layout();
    let meta = ex.meta(active, compacting, paused, elapsed_ms, finished_ms);
    let expanded = state.expanded_exchanges.contains(&index);
    let changes: &[_] = if !active && let Some(fin) = &ex.final_msg {
        ex.changes.get_or_init(|| {
            let mut msgs: Vec<&Message> = ex.intermediate.iter().collect();
            msgs.push(fin);
            exchange_file_changes(&msgs, tools, cwd)
        })
    } else {
        &[]
    };
    let mut action = None;
    let mb = if is_last { 0.0 } else { layout.thread_inset };
    ui.column().w_fill().pb(mb).children(|ui| {
        if let Some(user) = &ex.user
            && let Some(UserAction::EditSubmit {
                user_index,
                raw_text,
                next_prompt,
            }) = motion::rise_in(ui, "u", |ui| {
                user_message::render(
                    ui,
                    state,
                    user,
                    &format!("ex:{index}:u"),
                    Placement::Prompt(ex.user_index, !disabled),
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
                    ex.final_msg
                        .as_ref()
                        .is_some_and(|m| !active || assistant::has_process_body(m)),
                    inner_width,
                );
            });
        }
        if let Some(fin) = &ex.final_msg {
            match motion::rise_in(ui, "a", |ui| {
                assistant::render(
                    ui,
                    state,
                    fin,
                    &format!("ex:{index}:f"),
                    index,
                    tools,
                    changes,
                    active,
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
            let after_output = si == 0 && (meta.show_status || ex.final_msg.is_some());
            let _ = motion::rise_in(ui, ("st", si), |ui| {
                user_message::render(
                    ui,
                    state,
                    steer,
                    &format!("ex:{index}:st:{si}"),
                    Placement::Trailing(after_output),
                    inner_width,
                )
            });
        }
    });
    action
}
