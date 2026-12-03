use serde_json::{Value, json};

use crate::{
    chat::Chat,
    protocol::{Event, ToolDetailsMeta},
};

pub fn apply_stream_event(chat: &mut Chat, event: Event) -> Option<Event> {
    match event {
        Event::AgentStart => {
            (chat.generating, chat.error) = (true, None);
            chat.ui.start_turn();
        }
        Event::AssistantStart => {
            (
                chat.stream.clear(),
                chat.thinking_stream.clear(),
                chat.ui.live_segments.clear(),
            );
            chat.ui.live_thinking_active = false;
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
            chat.ui.live_thinking_active = false;
            chat.ui.live_rounds.push(msg);
        }
        Event::CompactionStart => {
            chat.ui.compacting = true;
            chat.ui
                .turn_started_at
                .get_or_insert_with(std::time::Instant::now);
        }
        Event::CompactionEnd(err) => {
            chat.ui.compacting = false;
            if let Some(error) = err {
                chat.error = Some(error);
            }
        }
        Event::Text(delta) => {
            chat.tool = None;
            chat.stream.push_str(&delta);
            chat.ui.push_live_text(&delta);
        }
        Event::ThinkingStart => chat.ui.live_thinking_active = true,
        Event::Thinking(delta) => {
            chat.ui.live_thinking_active = true;
            chat.thinking_stream.push_str(&delta);
        }
        Event::ThinkingEnd => chat.ui.live_thinking_active = false,
        Event::ToolStart(exec) => {
            chat.tool = Some(exec.name.clone());
            chat.ui.push_live_tool(exec);
        }
        Event::ToolUpdate { id, output } => {
            if let Some(tool) = chat.ui.live_tools.get_mut(&id) {
                tool.output = output;
            }
        }
        Event::ToolEnd {
            id,
            output,
            is_error,
            meta,
        } => {
            apply_tool_end(chat, &id, output, is_error, meta);
        }
        other => return Some(other),
    }
    None
}

pub fn apply_tool_end(
    chat: &mut Chat,
    id: &str,
    output: String,
    is_error: bool,
    meta: ToolDetailsMeta,
) {
    if let Some(tool) = chat.ui.live_tools.get_mut(id) {
        (tool.output, tool.is_error, tool.running) = (output, is_error, false);
        (tool.diff, tool.additions, tool.deletions) = (meta.diff, meta.additions, meta.deletions);
    }
    if chat.tool.is_some() && !chat.ui.live_tools.values().any(|t| t.running) {
        chat.tool = None;
    }
}

pub fn edit_and_resend(chat: &mut Chat, user_index: usize, raw_text: &str, next_prompt: String) {
    if !chat.connected || chat.busy() {
        return;
    }
    chat.ui.pending_edit_prompt = Some(next_prompt);
    chat.send_command(json!({
        "type": "rewind_before",
        "id": "rewind_before",
        "userIndex": user_index,
        "rawText": raw_text,
    }));
}

pub fn fork_from_turn(chat: &mut Chat, user_index: usize) {
    if !chat.connected || chat.busy() || chat.is_ephemeral() {
        return;
    }
    chat.ui.pending_fork_user = Some(user_index);
    chat.send_command(crate::protocol::command("get_branch_fork_messages"));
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
    if data["cancelled"].as_bool() != Some(true) {
        chat.refreshing_projects = true;
        chat.send_command(crate::protocol::command("get_state"));
        chat.send_command(crate::protocol::command("get_session_stats"));
        chat.load_history();
    }
}

pub fn handle_fork_lookup(chat: &mut Chat, data: &Value) {
    let Some(user_index) = chat.ui.pending_fork_user.take() else {
        return;
    };
    let next_entry = data["messages"]
        .as_array()
        .and_then(|list| list.get(user_index + 1))
        .and_then(|item| item["entryId"].as_str());
    if let Some(entry_id) = next_entry {
        chat.send_command(json!({ "type": "fork", "id": "fork", "entryId": entry_id }));
    } else {
        chat.send_command(json!({ "type": "clone", "id": "clone" }));
    }
}
