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
}

pub fn group_into_exchanges(chat: &Chat) -> Vec<Exchange> {
    let mut all: Vec<Message> = chat
        .messages
        .iter()
        .filter(|m| m.role != "toolResult" && m.role != "system")
        .cloned()
        .collect();
    if let Some(prompt) = &chat.prompt {
        all.push(Message {
            role: "user".into(),
            text: prompt.clone(),
            images: chat.prompt_images.clone(),
            timestamp: chat.ui.turn_started_ms,
            ..Message::default()
        });
    }
    for round in &chat.ui.live_rounds {
        all.push(round.clone());
    }
    if let Some(live) = build_live_assistant(chat) {
        all.push(live);
    }
    let live_thinking = chat.busy() && chat.ui.live_thinking_active;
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
        buffer.push(msg);
        started = true;
    }
    if started {
        result.push(build_exchange(user, buffer, live_thinking));
    }
    let mut ordinal = 0usize;
    for ex in &mut result {
        if ex.user.is_some() {
            ex.user_index = Some(ordinal);
            ordinal += 1;
        }
    }
    result
}

fn build_exchange(user: Option<Message>, buffer: Vec<Message>, live_thinking: bool) -> Exchange {
    let assistants = merge_tool_rounds(&buffer, live_thinking);
    let raw_final = assistants.last().cloned();
    let prev = if assistants.len() > 1 {
        assistants[..assistants.len() - 1].to_vec()
    } else {
        Vec::new()
    };
    let (intermediate, final_msg) = split_tool_rounds(prev, raw_final.clone(), live_thinking);
    let (others, trailing_steers) = partition_side(&buffer);
    let started_at = user
        .as_ref()
        .and_then(|u| u.timestamp)
        .or_else(|| assistants.first().and_then(|a| a.timestamp));
    let ended_at = raw_final.as_ref().and_then(end_time_of);
    Exchange {
        user,
        user_index: None,
        intermediate,
        final_msg,
        others,
        trailing_steers,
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
