use std::collections::HashMap;

use cpui::Ui;

use super::{
    assistant_footer, error_block,
    exchange_tools::segment_view,
    file_change_card,
    file_change_collect::FileChange,
    state::UiState,
    thinking, tool_images,
    types::{Message, ToolExec},
};
use crate::{markdown, skin};

pub enum AssistantAction {
    Fork,
    OpenReview(Option<String>),
}

enum GroupedSeg<'a> {
    Text(&'a str),
    Tools(Vec<&'a str>),
}

fn group_segments(segments: &[super::types::MessageSegment]) -> Vec<GroupedSeg<'_>> {
    let mut out: Vec<GroupedSeg<'_>> = Vec::new();
    for seg in segments {
        if seg.kind == "text" && !seg.text.trim().is_empty() {
            out.push(GroupedSeg::Text(&seg.text));
        } else if seg.kind == "toolCall" {
            if let Some(GroupedSeg::Tools(ids)) = out.last_mut() {
                ids.push(&seg.id);
            } else {
                out.push(GroupedSeg::Tools(vec![&seg.id]));
            }
        }
    }
    out
}

pub(super) fn failure_text(msg: &Message) -> Option<String> {
    if msg.stop_reason.as_deref() == Some("aborted") {
        return None;
    }
    if let Some(err) = msg
        .error_message
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        return Some(err.to_owned());
    }
    if msg.is_error && !msg.text.trim().is_empty() {
        return Some(msg.text.clone());
    }
    if let Some(reason) = msg.stop_reason.as_deref()
        && (matches!(reason, "length" | "error")
            || (reason == "stop"
                && msg.text.trim().is_empty()
                && msg.tools.is_empty()
                && msg.segments.is_empty()
                && msg.images.is_empty()))
    {
        return Some(format!("stopReason: {reason}"));
    }
    None
}

pub(super) fn has_process_body(msg: &Message) -> bool {
    !msg.thinking.trim().is_empty()
        || msg.live_thinking
        || failure_text(msg).is_some()
        || segment_view(msg)
            .iter()
            .any(|s| s.kind == "toolCall" || (s.kind == "text" && !s.text.trim().is_empty()))
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    msg: &Message,
    prior: &[Message],
    msg_key: &str,
    exchange_idx: usize,
    tools: &HashMap<String, ToolExec>,
    changes: &[FileChange],
    streaming: bool,
    hide_footer: bool,
    forkable: bool,
    turn_metrics: Option<&super::token_metrics::TurnTokenSummary>,
    inner_width: f32,
) -> Option<AssistantAction> {
    let layout = skin::layout();
    let failure = msg
        .timestamp
        .and_then(|t| state.compaction_errors.get(&t))
        .cloned()
        .or_else(|| failure_text(msg));
    let source = segment_view(msg);
    let segments = if msg.is_error && msg.error_message.is_none() {
        Vec::new()
    } else {
        group_segments(&source)
    };
    let live = state.live_tools.clone();
    let lookup = |id: &&str| live.get(*id).or_else(|| tools.get(*id));
    let thinking_active = streaming
        && state.live_thinking_active
        && (msg.live_thinking || !msg.thinking.trim().is_empty());
    let can_fold_think = thinking_active
        && matches!(segments.last(), Some(GroupedSeg::Tools(ids)) if ids.iter().any(|id| lookup(id).is_some()));
    let standalone_think = thinking_active && !can_fold_think;
    let folded_think = can_fold_think.then_some(msg.thinking.as_str());
    let has_body =
        standalone_think || !segments.is_empty() || !changes.is_empty() || failure.is_some();
    if !has_body {
        return None;
    }
    let hover_key = format!("asst:{msg_key}");
    let hovered = state.is_hovered(&hover_key);
    let time_opacity = ui.animate(("asst-time", msg_key), if hovered { 1.0 } else { 0.0 });
    let mut action = None;
    let (_, art) = ui
        .column()
        .w_fill()
        .gap(layout.message_gap)
        .children_with_response(|ui| {
            if standalone_think {
                let think_key = format!("{msg_key}:think");
                thinking::render_active(ui, state, &think_key, &msg.thinking);
            }
            let last_idx = segments.len().saturating_sub(1);
            for (idx, seg) in segments.iter().enumerate() {
                let is_last = idx == last_idx;
                match seg {
                    GroupedSeg::Text(text) => {
                        let active_stream = streaming && !thinking_active && is_last;
                        let seg_key = format!("{msg_key}:s{idx}");
                        let reads: Vec<_> = if text.contains("![") {
                            prior
                                .iter()
                                .flat_map(|m| &m.segments)
                                .filter(|s| s.kind == "toolCall" && s.name == "read")
                                .filter_map(|s| live.get(&s.id).or_else(|| tools.get(&s.id)))
                                .filter(|t| !t.is_error && !t.running && t.images.len() == 1)
                                .collect()
                        } else {
                            Vec::new()
                        };
                        markdown::ui_with_images_in_width(
                            ui,
                            Some(state),
                            Some(&seg_key),
                            text,
                            active_stream,
                            &reads,
                            Some(inner_width),
                        );
                    }
                    GroupedSeg::Tools(ids) => {
                        let execs: Vec<&ToolExec> = ids.iter().filter_map(lookup).collect();
                        let gkey = format!("{msg_key}:g{idx}");
                        tool_images::render_groups(
                            ui,
                            state,
                            &gkey,
                            &execs,
                            if is_last { folded_think } else { None },
                        );
                    }
                }
            }
            if let Some(path) = file_change_card::render(ui, state, exchange_idx, changes) {
                action = Some(AssistantAction::OpenReview(path));
            }
            if let Some(err) = &failure {
                error_block::render(ui, state, msg_key, err, msg.repeated_errors);
            }
            if !hide_footer
                && (failure.is_none() || !segments.is_empty())
                && !streaming
                && assistant_footer::render(
                    ui,
                    state,
                    msg,
                    msg_key,
                    forkable,
                    time_opacity,
                    turn_metrics,
                )
            {
                action = Some(AssistantAction::Fork);
            }
        });
    state.track_hover(ui, art.rect(), hover_key);
    action
}
