use serde_json::Value;

use crate::{
    chat_ui::{
        live_steer::{parse_user_end, string_array},
        types::{Message, MessageSegment},
    },
    protocol::{Event, ToolExec, extract_details_meta, extract_result_text, summarize_args_value},
};

pub use super::rpc_actions::{
    apply_stream_event, edit_and_resend, fork_from_turn, handle_fork_lookup,
    handle_rewind_response, sync_forked,
};

pub fn parse_event(line: &str) -> Option<Event> {
    let mut frame: Value = serde_json::from_str(line).ok()?;
    match frame["type"].as_str()? {
        "response" => Some(Event::Response {
            id: frame["id"].as_str().map(str::to_owned),
            command: frame["command"].as_str()?.into(),
            result: if frame["success"].as_bool() == Some(true) {
                Ok(frame["data"].take())
            } else {
                Err(frame["error"].as_str().unwrap_or("Pi 命令失败").into())
            },
        }),
        "agent_start" => Some(Event::AgentStart),
        "message_start" => (frame["message"]["role"].as_str() == Some("assistant"))
            .then_some(Event::AssistantStart),
        "message_end" => match frame["message"]["role"].as_str() {
            Some("assistant") => parse_assistant_end(&frame["message"]),
            Some("user") => parse_user_end(&frame["message"]),
            _ => None,
        },
        "session_info_changed" => Some(Event::SessionInfoChanged(
            frame["name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
        )),
        "queue_update" => Some(Event::QueueUpdate {
            follow_up: string_array(&frame["followUp"]),
        }),
        "extension_error" => frame["error"]
            .as_str()
            .map(|m| Event::MessageError(m.into())),
        "compaction_start" => Some(Event::CompactionStart),
        "compaction_end" => Some(Event::CompactionEnd(
            frame["errorMessage"].as_str().map(str::to_owned),
        )),
        "message_update" => parse_delta(&frame),
        "tool_execution_start" => parse_tool_start(&frame),
        "tool_execution_update" => Some(Event::ToolUpdate {
            id: frame["toolCallId"].as_str()?.to_owned(),
            output: extract_result_text(&frame["partialResult"]),
            meta: extract_details_meta(&frame["partialResult"]),
        }),
        "tool_execution_end" => Some(Event::ToolEnd {
            id: frame["toolCallId"].as_str()?.to_owned(),
            output: extract_result_text(&frame["result"]),
            images: super::tool_images::from_result(&frame["result"]),
            is_error: frame["isError"].as_bool().unwrap_or(false),
            meta: extract_details_meta(&frame["result"]),
        }),
        "agent_settled" => Some(Event::Settled {
            aborted: frame["aborted"].as_bool().unwrap_or(false),
        }),
        "extension_ui_request" => serde_json::from_value(frame).ok().map(Event::Request),
        "account_notice" | "account_prompt" | "account_prompt_closed" => {
            Some(Event::Account(frame))
        }
        "piazza_swarm_view" => Some(Event::SwarmView(
            serde_json::from_value(frame["view"].clone()).ok().flatten(),
        )),
        _ => None,
    }
}

fn parse_assistant_end(msg: &Value) -> Option<Event> {
    if msg["role"].as_str() != Some("assistant") {
        return None;
    }
    let mut segments = Vec::new();
    let mut thinking_parts = Vec::new();
    if let Some(arr) = msg["content"].as_array() {
        for (idx, block) in arr.iter().enumerate() {
            match block["type"].as_str().unwrap_or("") {
                "text" => {
                    let t = block["text"].as_str().unwrap_or("").to_owned();
                    segments.push(MessageSegment {
                        kind: "text".into(),
                        phase: super::phase::MessagePhase::from_block(block, msg),
                        text: t,
                        ..Default::default()
                    });
                }
                "thinking" => {
                    if let Some(t) = block["thinking"].as_str().filter(|s| !s.is_empty()) {
                        thinking_parts.push(t.to_owned());
                    }
                }
                "toolCall" => {
                    let name = block["name"].as_str().unwrap_or("tool").to_owned();
                    let args = &block["arguments"];
                    let id = block["id"]
                        .as_str()
                        .map_or_else(|| format!("{name}:{idx}"), str::to_owned);
                    segments.push(MessageSegment {
                        kind: "toolCall".into(),
                        id,
                        summary: summarize_args_value(&name, args),
                        args_json: serde_json::to_string_pretty(args).unwrap_or_default(),
                        command_arg: args
                            .get("command")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        name,
                        ..Default::default()
                    });
                }
                _ => {}
            }
        }
    }
    let stop_reason = msg["stopReason"].as_str().map(str::to_owned);
    let is_error = msg["isError"].as_bool().unwrap_or(false);
    let usage = parse_usage(&msg["usage"]);
    let context_tokens =
        if !is_error && !matches!(stop_reason.as_deref(), Some("aborted" | "error")) {
            parse_usage_tokens(&msg["usage"], usage)
        } else {
            None
        };
    Some(Event::AssistantEnd(Message {
        role: "assistant".into(),
        text: super::phase::joined_text(&segments),
        thinking: thinking_parts.join("\n\n"),
        segments,
        error_message: msg["errorMessage"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                if stop_reason.as_deref() == Some("length") {
                    msg["rawStopReason"].as_str()
                } else {
                    None
                }
            })
            .map(str::to_owned),
        stop_reason,
        is_error,
        timestamp: msg["timestamp"].as_u64(),
        context_tokens,
        usage,
        ..Message::default()
    }))
}

fn parse_usage(usage: &Value) -> Option<crate::chat_ui::types::MessageUsage> {
    let obj = usage.as_object()?;
    let pick = |keys: &[&str]| -> u64 {
        keys.iter()
            .find_map(|k| obj.get(*k).and_then(Value::as_u64))
            .unwrap_or(0)
    };
    let input = pick(&["input", "inputTokens", "promptTokens"]);
    let output = pick(&["output", "outputTokens", "completionTokens"]);
    let cache_read = pick(&["cacheRead", "cacheReadInputTokens"]);
    let cache_write = pick(&["cacheWrite", "cacheCreationInputTokens"]);
    let reasoning = pick(&["reasoning", "reasoningTokens"]);
    (input + output + cache_read + cache_write > 0).then_some(crate::chat_ui::types::MessageUsage {
        input,
        output,
        cache_read,
        cache_write,
        reasoning,
    })
}

fn parse_usage_tokens(
    usage: &Value,
    parsed: Option<crate::chat_ui::types::MessageUsage>,
) -> Option<u64> {
    if let Some(u) = parsed {
        let sum = u.input + u.cache_read + u.cache_write + u.output;
        if sum > 0 {
            return Some(sum);
        }
    }
    let obj = usage.as_object()?;
    let total = ["totalTokens", "total"]
        .iter()
        .find_map(|k| obj.get(*k).and_then(Value::as_u64))
        .unwrap_or(0);
    (total > 0).then_some(total)
}

fn parse_tool_start(frame: &Value) -> Option<Event> {
    let name = frame["toolName"].as_str()?.to_owned();
    let id = frame["toolCallId"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| name.clone());
    let args = &frame["args"];
    Some(Event::ToolStart(ToolExec {
        id,
        summary: summarize_args_value(&name, args),
        args_json: serde_json::to_string_pretty(args).unwrap_or_default(),
        command_arg: args
            .get("command")
            .and_then(Value::as_str)
            .map(str::to_owned),
        name,
        running: true,
        ..ToolExec::default()
    }))
}

fn parse_delta(frame: &Value) -> Option<Event> {
    let event = &frame["assistantMessageEvent"];
    match event["type"].as_str()? {
        "text_delta" => Some(Event::Text(event["delta"].as_str()?.to_owned())),
        "thinking_start" => Some(Event::ThinkingStart),
        "thinking_delta" => Some(Event::Thinking(event["delta"].as_str()?.to_owned())),
        "thinking_end" => Some(Event::ThinkingEnd),
        _ => None,
    }
}
