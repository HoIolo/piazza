use super::{MessageSegment, ToolExec, UiState, now_ms};
use crate::{
    chat::Chat,
    protocol::{Event, ToolDetailsMeta},
};
use std::{sync::Arc, time::Instant};

impl UiState {
    pub fn track_timeline_event(&mut self, event: &Event) {
        if matches!(
            event,
            Event::ThinkingStart
                | Event::ThinkingEnd
                | Event::AssistantStart
                | Event::AssistantEnd(_)
                | Event::UserEnd(_)
                | Event::Text(_)
                | Event::Thinking(_)
                | Event::ToolStart(_)
                | Event::ToolEnd { .. }
        ) || matches!(event, Event::ToolUpdate { meta, .. } if meta.subagent.is_some() || meta.swarm.is_some())
        {
            self.timeline_revision = self.timeline_revision.wrapping_add(1);
        }
    }

    pub fn start_turn(&mut self) {
        self.timeline_revision = self.timeline_revision.wrapping_add(1);
        (
            Arc::make_mut(&mut self.live_tools).clear(),
            self.live_order.clear(),
            self.live_rounds.clear(),
            self.live_segments.clear(),
            self.pending_steers.clear(),
            self.pending_follow_ups.clear(),
            self.follow_up_queue.clear(),
        );
        self.stream_reveal.clear();
        (
            self.live_thinking_active,
            self.paused,
            self.prompt_confirmed,
        ) = (false, false, false);
        (self.turn_started_at, self.turn_started_ms) = (Some(Instant::now()), Some(now_ms()));
        self.live_speed.begin_round();
    }

    pub fn ensure_turn_started(&mut self) {
        if self.turn_started_at.is_none() {
            self.start_turn();
        }
    }

    pub fn finish_turn(&mut self, aborted: bool) {
        if let Some(started) = self.turn_started_at.take() {
            self.last_turn_duration_ms = Some(started.elapsed().as_millis() as u64);
        }
        self.live_speed.clear_live();
        (
            self.turn_started_ms,
            self.compacting,
            self.paused,
            self.live_thinking_active,
            self.prompt_confirmed,
        ) = (None, false, aborted, false, false);
        (
            Arc::make_mut(&mut self.live_tools).clear(),
            self.live_order.clear(),
            self.live_rounds.clear(),
            self.live_segments.clear(),
            self.pending_steers.clear(),
            self.pending_follow_ups.clear(),
            self.follow_up_queue.clear(),
        );
    }

    pub fn push_live_text(&mut self, delta: &str) {
        self.live_thinking_active = false;
        if let Some(last) = self.live_segments.last_mut().filter(|s| s.kind == "text") {
            last.text.push_str(delta);
        } else {
            self.live_segments.push(MessageSegment {
                kind: "text".into(),
                text: delta.into(),
                ..Default::default()
            });
        }
    }

    pub fn push_live_tool(&mut self, exec: ToolExec) {
        self.live_thinking_active = false;
        let id = exec.id.clone();
        let in_rounds = self.live_rounds.iter().any(|r| {
            r.segments
                .iter()
                .any(|s| s.kind == "toolCall" && s.id == id)
        });
        if !self.live_tools.contains_key(&id) {
            self.live_order.push(id.clone());
            if !in_rounds {
                self.live_segments.push(MessageSegment {
                    kind: "toolCall".into(),
                    id: id.clone(),
                    name: exec.name.clone(),
                    summary: exec.summary.clone(),
                    args_json: exec.args_json.clone(),
                    ..Default::default()
                });
            }
        }
        Arc::make_mut(&mut self.live_tools).insert(id, exec);
    }
}

pub fn apply_tool_end(
    chat: &mut Chat,
    id: &str,
    output: String,
    images: Vec<crate::chat_ui::types::MessageImage>,
    is_error: bool,
    meta: ToolDetailsMeta,
) {
    if let Some(tool) = Arc::make_mut(&mut chat.ui.live_tools).get_mut(id) {
        tool.images = images;
        (tool.output, tool.is_error, tool.running) = (output, is_error, false);
        (tool.diff, tool.additions, tool.deletions) = (meta.diff, meta.additions, meta.deletions);
        if meta.subagent.is_some() {
            tool.subagent = meta.subagent;
        }
        if meta.swarm.is_some() {
            tool.swarm = meta.swarm;
        }
    }
    if chat.tool.is_some() && !chat.ui.live_tools.values().any(|t| t.running) {
        chat.tool = None;
    }
}
