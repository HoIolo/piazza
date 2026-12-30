use std::collections::HashMap;

use cpui::Ui;

use super::{
    assistant, bash_item,
    exchange::Exchange,
    state::UiState,
    types::{Message, ToolExec},
    user_message,
};
use crate::skin;

/// Exact React `ProcessArea.tsx`: intermediate rounds, bash executions, and steers sorted by time.
#[allow(clippy::too_many_arguments)]
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    ex: &Exchange,
    index: usize,
    is_last_steer_container: bool,
    tools: &HashMap<String, ToolExec>,
    active: bool,
    has_final: bool,
    inner_width: f32,
) {
    let layout = skin::layout();
    let mut items: Vec<(u64, bool, usize, &Message)> = Vec::new();
    for (i, m) in ex.others.iter().enumerate() {
        items.push((m.timestamp.unwrap_or(0), false, i, m));
    }
    for (i, m) in ex.intermediate.iter().enumerate() {
        items.push((m.timestamp.unwrap_or(0), true, i, m));
    }
    items.sort_by_key(|(ts, _, _, _)| *ts);
    let last_inter = ex.intermediate.len().saturating_sub(1);
    let last_user_idx = items
        .iter()
        .rposition(|(_, _, _, m)| m.role == "user");
    let pb = if has_final { layout.message_gap } else { 0.0 };
    ui.column()
        .w_fill()
        .gap(layout.message_gap)
        .pb(pb)
        .children(|ui| {
            for (pos, (_, is_inter, idx, msg)) in items.into_iter().enumerate() {
                match msg.role.as_str() {
                    "assistant" => {
                        let is_last_inter = is_inter && idx == last_inter;
                        let rev = (state.history_revision, inner_width.to_bits(), is_last_inter);
                        ui.key(("round", idx), |ui| {
                            ui.measured_row(rev, is_last_inter, |ui| {
                                let _ = assistant::render(
                                    ui,
                                    state,
                                    msg,
                                    &ex.intermediate[..idx],
                                    &format!("ex:{index}:p:{idx}"),
                                    index,
                                    tools,
                                    &[],
                                    active && is_last_inter,
                                    true,
                                    false,
                                    None,
                                    inner_width,
                                );
                            })
                        });
                    }
                    "bashExecution" => bash_item::render(ui, msg),
                    "user" => {
                        let steer_flying = state.send_flight.matches_steer(
                            is_last_steer_container,
                            last_user_idx == Some(pos),
                            msg,
                        );
                        let _ = user_message::render(
                            ui,
                            state,
                            msg,
                            &format!("ex:{index}:pu:{idx}"),
                            user_message::Placement::InProcess,
                            inner_width,
                            steer_flying,
                        );
                    }
                    _ => {}
                }
            }
        });
}
