use super::{
    exchange_merge::{merge_tool_rounds, split_tool_rounds},
    exchange_tools::build_live_assistant,
    format::parse_iso_ms,
    types::Message,
};
use crate::chat::Chat;

#[derive(Clone, Debug, Default)]
pub struct Exchange {
    pub user: Option<Message>,
    pub user_index: Option<usize>,
    pub intermediate: Vec<Message>,
    pub final_msg: Option<Message>,
    pub others: Vec<Message>,
    pub trailing_steers: Vec<Message>,
    pub duration_ms: Option<u64>,
    pub changes: std::sync::OnceLock<Vec<super::file_change_collect::FileChange>>,
}

#[cfg(test)]
pub fn group_into_exchanges(chat: &Chat) -> Vec<Exchange> {
    group_from(chat, 0, 0)
}

pub fn history(messages: &[Message]) -> Vec<Exchange> {
    group(visible(messages), false, 0)
}

fn visible(messages: &[Message]) -> Vec<Message> {
    messages
        .iter()
        .filter(|m| m.role != "system")
        // Keep toolResult timestamps so interrupted turns measure elapsed time accurately,
        // without cloning toolResult text or image payloads.
        .map(|m| {
            if m.role == "toolResult" {
                Message {
                    role: m.role.clone(),
                    timestamp: m.timestamp,
                    completed_at: m.completed_at.clone(),
                    ..Message::default()
                }
            } else {
                // A saved thought (including an aborted one) never owns the live preview.
                Message {
                    thinking: String::new(),
                    ..m.clone()
                }
            }
        })
        .collect()
}

pub fn group_from(chat: &Chat, start: usize, ordinal: usize) -> Vec<Exchange> {
    let mut all = visible(&chat.messages[start..]);
    if let Some(prompt) = &chat.prompt {
        all.push(Message {
            role: "user".into(),
            text: prompt.clone(),
            images: chat.prompt_images.clone(),
            timestamp: chat.ui.turn_started_ms,
            ..Message::default()
        });
    }
    all.extend(visible(&chat.ui.live_rounds));
    if let Some(live) = build_live_assistant(chat) {
        all.push(live);
    }
    for steer in &chat.ui.pending_steers {
        all.push(steer.message.clone());
    }
    group(all, chat.busy() && chat.ui.live_thinking_active, ordinal)
}

fn group(all: Vec<Message>, live_thinking: bool, mut ordinal: usize) -> Vec<Exchange> {
    let mut result = Vec::new();
    let (mut user, mut buffer, mut started) = (None, Vec::new(), false);
    for msg in all {
        if msg.role == "user" && !msg.steered {
            if started {
                result.push(build_exchange(
                    user.take(),
                    std::mem::take(&mut buffer),
                    false,
                ));
            }
            user = Some(msg);
            started = true;
            continue;
        }
        if msg.role == "toolResult" && !started {
            continue;
        }
        buffer.push(msg);
        started = true;
    }
    if started {
        result.push(build_exchange(user, buffer, live_thinking));
    }
    for ex in &mut result {
        if ex.user.is_some() {
            ex.user_index = Some(ordinal);
            ordinal += 1;
        }
    }
    result
}

fn build_exchange(user: Option<Message>, buffer: Vec<Message>, live_thinking: bool) -> Exchange {
    let mut assistants = merge_tool_rounds(&buffer, live_thinking);
    let (others, trailing_steers) = partition_side(&buffer);
    let started_at = user
        .as_ref()
        .and_then(|u| u.timestamp)
        .or_else(|| assistants.first().and_then(|a| a.timestamp));
    let ended_at = buffer
        .iter()
        .filter(|m| m.role != "user")
        .filter_map(end_time_of)
        .max()
        .or_else(|| assistants.last().and_then(end_time_of));
    let raw_final = assistants.pop();
    let (mut intermediate, final_msg) = split_tool_rounds(assistants, raw_final, live_thinking);
    // Keep interruption boundaries during merging, but never measure a hidden row.
    intermediate.retain(super::assistant::has_process_body);
    Exchange {
        user,
        user_index: None,
        intermediate,
        final_msg,
        others,
        trailing_steers,
        changes: Default::default(),
        duration_ms: started_at.zip(ended_at).map(|(s, e)| e.saturating_sub(s)),
    }
}

fn end_time_of(msg: &Message) -> Option<u64> {
    msg.completed_at
        .as_deref()
        .and_then(parse_iso_ms)
        .or(msg.timestamp)
}

fn partition_side(buffer: &[Message]) -> (Vec<Message>, Vec<Message>) {
    let last_asst = buffer.iter().rposition(|m| m.role == "assistant");
    let (mut others, mut trailing) = (Vec::new(), Vec::new());
    for (idx, m) in buffer.iter().enumerate() {
        if m.role == "bashExecution" {
            others.push(m.clone());
        } else if m.role == "user" && m.steered {
            if last_asst.is_none_or(|la| idx > la) {
                trailing.push(m.clone());
            } else {
                others.push(m.clone());
            }
        }
    }
    (others, trailing)
}
