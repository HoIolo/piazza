use crate::chat_ui::{
    phase::MessagePhase,
    types::{Message, MessageImage, MessageSegment, extract_details_meta, summarize_args_value},
};
use serde_json::Value;

fn short(text: &str, limit: usize) -> String {
    match text.char_indices().nth(limit) {
        Some((i, _)) => format!("{}\n…（预览已截断）", &text[..i]),
        None => text.to_owned(),
    }
}

fn tool(block: &Value, id: &str, index: usize) -> MessageSegment {
    let name = block["name"].as_str().unwrap_or("tool");
    let args = &block["arguments"];
    MessageSegment {
        kind: "toolCall".into(),
        name: name.into(),
        id: block["id"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{id}:{index}")),
        summary: summarize_args_value(name, args),
        args_json: short(
            &serde_json::to_string_pretty(args).unwrap_or_default(),
            16_000,
        ),
        command_arg: args["command"].as_str().map(|s| short(s, 16_000)),
        ..Default::default()
    }
}

fn text(m: &mut Message, raw: &str, phase: MessagePhase, left: &mut usize) {
    if *left == 0 {
        return;
    }
    let value = short(raw, *left);
    *left = left.saturating_sub(value.chars().count());
    if !m.text.is_empty() {
        m.text.push('\n');
    }
    m.text.push_str(&value);
    if m.role == "assistant" {
        m.segments.push(MessageSegment {
            kind: "text".into(),
            text: value,
            phase,
            ..Default::default()
        });
    }
}

// Build display data only. Never deserialize caller-supplied UI state or
// history references, and never copy reasoning or provider signatures.
pub(super) fn message(raw: &Value, id: &str) -> Option<Message> {
    let role = raw["role"].as_str()?;
    if !matches!(role, "user" | "assistant" | "toolResult") {
        return None;
    }
    let mut m = Message {
        role: role.to_owned(),
        tool_call_id: raw["toolCallId"].as_str().map(str::to_owned),
        tool_name: raw["toolName"].as_str().map(str::to_owned),
        timestamp: raw["timestamp"].as_u64(),
        is_error: raw["isError"] == true,
        error_message: raw["errorMessage"]
            .as_str()
            .or_else(|| {
                if raw["stopReason"] == "length" {
                    raw["rawStopReason"].as_str()
                } else {
                    None
                }
            })
            .map(|s| short(s, 2000)),
        stop_reason: raw["stopReason"].as_str().map(str::to_owned),
        details: raw
            .get("details")
            .filter(|v| v.is_object())
            .map(|_| extract_details_meta(raw)),
        ..Default::default()
    };
    let mut left = if role == "toolResult" { 1600 } else { 32_000 };
    if let Some(s) = raw["content"].as_str() {
        text(
            &mut m,
            s,
            MessagePhase::from_block(&Value::Null, raw),
            &mut left,
        );
    }
    for (index, block) in raw["content"].as_array().into_iter().flatten().enumerate() {
        match block["type"].as_str()? {
            "text" => text(
                &mut m,
                block["text"].as_str()?,
                MessagePhase::from_block(block, raw),
                &mut left,
            ),
            "toolCall" if role == "assistant" => m.segments.push(tool(block, id, index)),
            "image" => m.images.push(MessageImage {
                mime_type: block["mimeType"].as_str().unwrap_or("image/png").into(),
                data: std::sync::Arc::new(block["data"].as_str()?.to_owned()),
                history_ref: None,
            }),
            _ => {}
        }
    }
    Some(m)
}
