use std::collections::HashMap;

use super::types::{Message, MessageSegment, ToolExec};
use crate::chat::Chat;

pub fn restore_tools(
    messages: &[Message],
    live: &HashMap<String, ToolExec>,
) -> HashMap<String, ToolExec> {
    let mut results: HashMap<&str, &Message> = HashMap::new();
    for msg in messages {
        if msg.role == "toolResult"
            && let Some(id) = msg.tool_call_id.as_deref()
        {
            results.insert(id, msg);
        }
    }
    let mut tools = HashMap::new();
    for msg in messages {
        if msg.role != "assistant" {
            continue;
        }
        for seg in effective_segments(msg) {
            if seg.kind != "toolCall" {
                continue;
            }
            let res = results.get(seg.id.as_str()).copied();
            let command_arg = seg.command_arg.or_else(|| {
                let args = serde_json::from_str::<serde_json::Value>(&seg.args_json).ok()?;
                args.get("command")?.as_str().map(str::to_owned)
            });
            let details = res.and_then(|r| r.details.as_ref());
            tools.insert(
                seg.id.clone(),
                ToolExec {
                    id: seg.id.clone(),
                    name: seg.name.clone(),
                    summary: seg.summary.clone(),
                    args_json: seg.args_json.clone(),
                    command_arg,
                    output: res.map(|r| r.text.clone()).unwrap_or_default(),
                    images: res.map(|r| r.images.clone()).unwrap_or_default(),
                    running: false,
                    is_error: res.is_some_and(|r| r.is_error),
                    diff: details.map(|d| d.diff.clone()).unwrap_or_default(),
                    additions: details.and_then(|d| d.additions),
                    deletions: details.and_then(|d| d.deletions),
                    subagent: details.and_then(|d| d.subagent.clone()),
                    swarm: details.and_then(|d| d.swarm.clone()),
                },
            );
        }
    }
    for (k, v) in live {
        tools.insert(k.clone(), v.clone());
    }
    tools
}

pub fn segment_view(msg: &Message) -> std::borrow::Cow<'_, [MessageSegment]> {
    if msg.segments.is_empty() {
        std::borrow::Cow::Owned(effective_segments(msg))
    } else {
        std::borrow::Cow::Borrowed(&msg.segments)
    }
}

pub fn effective_segments(msg: &Message) -> Vec<MessageSegment> {
    if !msg.segments.is_empty() {
        return msg.segments.clone();
    }
    let mut out = Vec::new();
    for (idx, t) in msg.tools.iter().enumerate() {
        let id = if t.id.is_empty() {
            format!("{}-{idx}", t.name)
        } else {
            t.id.clone()
        };
        out.push(MessageSegment {
            kind: "toolCall".into(),
            id,
            name: t.name.clone(),
            summary: t.summary.clone(),
            args_json: t.args_json.clone(),
            command_arg: None,
            ..MessageSegment::default()
        });
    }
    if !msg.text.trim().is_empty() {
        out.push(MessageSegment {
            kind: "text".into(),
            text: msg.text.clone(),
            ..MessageSegment::default()
        });
    }
    out
}

pub fn was_paused(messages: &[Message]) -> bool {
    for msg in messages.iter().rev() {
        if msg.role == "assistant" {
            return msg.stop_reason.as_deref() == Some("aborted");
        }
        if msg.role == "user" {
            return false;
        }
    }
    false
}

pub fn build_live_assistant(chat: &Chat) -> Option<Message> {
    let live_thinking = chat.busy() && chat.ui.live_thinking_active;
    let thinking = if live_thinking {
        chat.thinking_stream.as_str()
    } else {
        ""
    };
    let has_content = !chat.ui.live_segments.is_empty()
        || !chat.stream.is_empty()
        || live_thinking
        || chat.tool.is_some();
    if !has_content {
        return None;
    }
    let mut segments = chat.ui.live_segments.clone();
    if segments.is_empty() && !chat.stream.is_empty() {
        segments.push(MessageSegment {
            kind: "text".into(),
            text: chat.stream.clone(),
            ..MessageSegment::default()
        });
    }
    Some(Message {
        role: "assistant".into(),
        text: chat.stream.clone(),
        thinking: thinking.into(),
        live_thinking,
        segments,
        timestamp: chat.ui.turn_started_ms,
        ..Message::default()
    })
}
