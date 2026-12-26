use serde_json::{Value, json};

use crate::{chat::Chat, protocol::Event};

pub fn apply_stream_event(chat: &mut Chat, event: Event) -> Option<Event> {
    chat.ui.track_timeline_event(&event);
    match event {
        Event::AgentStart => {
            (chat.generating, chat.error) = (true, None);
            chat.ui.ensure_turn_started();
        }
        Event::AssistantStart => {
            (
                chat.stream.clear(),
                chat.thinking_stream.clear(),
                chat.ui.live_segments.clear(),
            );
            chat.ui.live_thinking_active = false;
            chat.ui.live_speed.begin_round();
        }
        Event::AssistantEnd(mut msg) => {
            if msg.stop_reason.as_deref() == Some("aborted")
                && msg.segments.is_empty()
                && !chat.ui.live_segments.is_empty()
            {
                msg.segments = std::mem::take(&mut chat.ui.live_segments);
                msg.text = std::mem::take(&mut chat.stream);
            } else {
                (chat.ui.live_segments.clear(), chat.stream.clear());
            }
            if msg.thinking.is_empty() && !chat.thinking_stream.is_empty() {
                msg.thinking = std::mem::take(&mut chat.thinking_stream);
            } else {
                chat.thinking_stream.clear();
            }
            if let Some(tokens) = msg.context_tokens.filter(|&t| t > 0) {
                let window = chat
                    .current_context_window()
                    .or_else(|| chat.context_usage.map(|(_, w)| w))
                    .unwrap_or(0);
                chat.context_usage = Some((tokens, window));
            }
            chat.ui.live_thinking_active = false;
            let timing = chat
                .ui
                .live_speed
                .finish_round(msg.usage.map(|u| u.output));
            if let Some(ts) = msg.timestamp {
                super::token_metrics::record_timing(&mut chat.ui.round_timings, ts, timing);
            }
            chat.ui.live_rounds.push(msg);
        }
        Event::UserEnd(msg) => crate::chat_ui::live_steer::apply_user_end(chat, msg),
        Event::SessionInfoChanged(name) => {
            chat.session_name = name;
            if !chat.is_ephemeral() {
                chat.session_persisted = true;
                chat.refreshing_projects = true;
            }
        }
        Event::QueueUpdate { follow_up } => {
            chat.ui.follow_up_queue = follow_up;
        }
        Event::CompactionStart => {
            chat.ui.compacting = true;
            chat.ui.live_thinking_active = false;
        }
        Event::CompactionEnd(err) => {
            chat.ui.compacting = false;
            if let Some(error) = err {
                // The worker reloads history after settling. Anchor the diagnostic
                // to the same assistant turn through that reload.
                if let Some(ts) = chat
                    .ui
                    .live_rounds
                    .last()
                    .filter(|m| m.role == "assistant" && m.stop_reason.as_deref() == Some("length"))
                    .and_then(|m| m.timestamp)
                {
                    chat.ui.compaction_errors.insert(ts, error);
                } else {
                    chat.error = Some(error);
                }
            } else {
                chat.context_usage = None;
            }
        }
        Event::Text(delta) => {
            if !delta.is_empty() {
                chat.ui.live_thinking_active = false;
                chat.ui.live_speed.on_delta(&delta);
            }
            chat.tool = None;
            chat.stream.push_str(&delta);
            chat.ui.push_live_text(&delta);
        }
        Event::ThinkingStart => chat.ui.live_thinking_active = true,
        Event::Thinking(delta) => {
            chat.ui.live_thinking_active = true;
            chat.ui.live_speed.on_delta(&delta);
            chat.thinking_stream.push_str(&delta);
        }
        Event::ThinkingEnd => chat.ui.live_thinking_active = false,
        Event::ToolStart(exec) => {
            chat.tool = Some(exec.name.clone());
            chat.ui.push_live_tool(exec);
        }
        Event::ToolUpdate { id, output, meta } => {
            if let Some(tool) = std::sync::Arc::make_mut(&mut chat.ui.live_tools).get_mut(&id) {
                tool.output = output;
                if meta.subagent.is_some() {
                    tool.subagent = meta.subagent;
                }
                if meta.swarm.is_some() {
                    tool.swarm = meta.swarm;
                }
            }
        }
        Event::ToolEnd {
            id,
            images,
            output,
            is_error,
            meta,
        } => {
            super::state::live_turn::apply_tool_end(chat, &id, output, images, is_error, meta);
        }
        other => return Some(other),
    }
    None
}

pub fn edit_and_resend(chat: &mut Chat, user_index: usize, raw_text: &str, next_prompt: String) {
    if (!chat.connected && !chat.sleeping) || chat.loading_history || chat.busy() {
        return;
    }
    if chat.send_command(json!({
        "type": "rewind_before",
        "id": "rewind_before",
        "userIndex": user_index,
        "rawText": raw_text,
    })) {
        chat.ui.pending_edit_prompt = Some(next_prompt);
    }
}

pub fn fork_from_turn(chat: &mut Chat, user_index: usize) {
    if (!chat.connected && !chat.sleeping) || chat.loading_history || chat.busy() || chat.is_ephemeral() {
        return;
    }
    if chat.send_command(crate::protocol::command("get_branch_fork_messages")) {
        chat.ui.pending_fork_user = Some(user_index);
        chat.loading_history = true;
    }
}

pub fn handle_rewind_response(chat: &mut Chat, data: &Value) {
    if data["cancelled"].as_bool() == Some(true) {
        chat.ui.pending_edit_prompt = None;
        return;
    }
    chat.load_history();
    if let Some(next_prompt) = chat.ui.pending_edit_prompt.take() {
        chat.draft = next_prompt;
        chat.submit();
    }
}

pub fn sync_forked(chat: &mut Chat, data: &Value) {
    chat.ui.pending_fork_user = None;
    chat.loading_history = false;
    if data["cancelled"].as_bool() != Some(true) {
        chat.reload_fork();
    }
}

pub fn handle_fork_lookup(chat: &mut Chat, data: &Value) {
    let Some(user_index) = chat.ui.pending_fork_user else {
        return;
    };
    let next_entry = data["messages"]
        .as_array()
        .and_then(|list| list.get(user_index + 1))
        .and_then(|item| item["entryId"].as_str());
    let request = if let Some(entry_id) = next_entry {
        json!({ "type": "fork", "id": "fork", "entryId": entry_id })
    } else {
        json!({ "type": "clone", "id": "clone" })
    };
    if !chat.send_command(request) {
        chat.ui.pending_fork_user = None;
        chat.loading_history = false;
    }
}
