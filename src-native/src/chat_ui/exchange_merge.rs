use super::{
    exchange::Exchange,
    exchange_tools::effective_segments,
    types::{Message, MessageSegment},
};

pub struct ExchangeMeta {
    pub has_process: bool,
    pub keep_open: bool,
    pub responded: bool,
    pub show_status: bool,
    pub status_duration: Option<u64>,
    pub expandable: bool,
}

impl Exchange {
    pub fn meta(
        &self,
        active: bool,
        compacting: bool,
        paused: bool,
        elapsed_ms: Option<u64>,
        finished_ms: Option<u64>,
    ) -> ExchangeMeta {
        let has_process = !self.intermediate.is_empty() || !self.others.is_empty();
        let aborted = self
            .final_msg
            .as_ref()
            .and_then(|m| m.stop_reason.as_deref())
            == Some("aborted");
        let keep_open = active || paused || aborted || self.final_msg.is_none();
        let responded = has_process
            || self.final_msg.as_ref().is_some_and(|m| {
                !m.segments.is_empty()
                    || !m.tools.is_empty()
                    || !m.text.trim().is_empty()
                    || !m.thinking.is_empty()
                    || m.live_thinking
            });
        ExchangeMeta {
            has_process,
            keep_open,
            responded,
            show_status: (has_process || active || self.duration_ms.is_some())
                && (!compacting || responded),
            status_duration: if active {
                elapsed_ms
            } else {
                finished_ms.or(self.duration_ms)
            },
            expandable: has_process && !keep_open,
        }
    }
}

fn has_err_or_abort(m: &Message) -> bool {
    m.error_message.is_some()
        || m.is_error
        || matches!(m.stop_reason.as_deref(), Some("error" | "aborted"))
}

fn is_visible(seg: &MessageSegment) -> bool {
    seg.kind != "text" || !seg.text.trim().is_empty()
}

/// Only combine consecutive, empty failed attempts. A partial reply, tool,
/// cancellation or a different error must keep its own place in the turn.
fn bare_error(m: &Message) -> Option<&str> {
    if m.role != "assistant"
        || m.stop_reason.as_deref() == Some("aborted")
        || !m.thinking.trim().is_empty()
        || m.live_thinking
        || !m.tools.is_empty()
        || !m.images.is_empty()
        || m.segments.iter().any(is_visible)
    {
        return None;
    }
    let reason = m
        .error_message
        .as_deref()
        .or_else(|| m.is_error.then_some(m.text.as_str()))?
        .trim();
    (!reason.is_empty() && (m.text.trim().is_empty() || m.text.trim() == reason)).then_some(reason)
}

/// Merges adjacent tool-only rounds
/// (ignoring whitespace-only text blocks) and trailing thinking-only rounds.
pub fn merge_tool_rounds(messages: &[Message], live_thinking: bool) -> Vec<Message> {
    let mut result: Vec<Message> = Vec::new();
    let mut can_merge_prev = false;
    let last_idx = messages
        .iter()
        .rposition(|m| m.role == "assistant")
        .unwrap_or(0);
    for (idx, msg) in messages.iter().enumerate() {
        if msg.role == "bashExecution" || msg.role == "user" {
            can_merge_prev = false;
            continue;
        }
        if msg.role != "assistant" {
            continue;
        }
        if idx > 0
            && let Some(reason) = bare_error(msg)
            && bare_error(&messages[idx - 1]) == Some(reason)
            && let Some(previous) = result.last_mut()
        {
            previous.repeated_errors += 1 + msg.repeated_errors;
            previous.completed_at.clone_from(&msg.completed_at);
            continue;
        }
        let mut segs = effective_segments(msg);
        super::phase::classify(&mut segs, msg.stop_reason.as_deref(), idx != last_idx);
        let vis: Vec<&MessageSegment> = segs.iter().filter(|s| is_visible(s)).collect();
        let only_tools = !vis.is_empty() && vis.iter().all(|s| s.kind == "toolCall");
        let thinking_only = live_thinking
            && idx == last_idx
            && !has_err_or_abort(msg)
            && vis.is_empty()
            && (!msg.thinking.is_empty() || msg.live_thinking);
        if can_merge_prev && (only_tools || thinking_only) {
            if let Some(prev) = result.last_mut() {
                prev.segments.extend(segs);
                prev.tools.clear();
                prev.completed_at = msg.completed_at.clone().or(prev.completed_at.take());
                prev.timestamp = prev.timestamp.or(msg.timestamp);
                prev.stop_reason = msg.stop_reason.clone().or(prev.stop_reason.take());
                prev.error_message = msg.error_message.clone().or(prev.error_message.take());
                prev.is_error |= msg.is_error;
                prev.live_thinking |= msg.live_thinking;
                prev.usage = super::token_metrics::merge_usage(prev.usage, msg.usage);
                if let Some(ts) = msg.timestamp
                    && prev.timestamp != Some(ts)
                {
                    prev.merged_timestamps.push(ts);
                }
                if !msg.thinking.is_empty() {
                    if !prev.thinking.is_empty() {
                        prev.thinking.push_str("\n\n");
                    }
                    prev.thinking.push_str(&msg.thinking);
                }
            }
            can_merge_prev = !has_err_or_abort(msg);
        } else {
            can_merge_prev =
                !has_err_or_abort(msg) && vis.last().is_some_and(|s| s.kind == "toolCall");
            let mut normalized = msg.clone();
            (normalized.segments, normalized.tools) = (segs, Vec::new());
            result.push(normalized);
        }
    }
    result
}

pub fn split_tool_rounds(
    mut intermediate: Vec<Message>,
    final_msg: Option<Message>,
    live_thinking: bool,
) -> (Vec<Message>, Option<Message>) {
    let Some(mut final_m) = final_msg else {
        return (intermediate, None);
    };
    if final_m.segments.is_empty() && !final_m.tools.is_empty() {
        final_m.segments = effective_segments(&final_m);
    }
    let Some(last_process) = final_m.segments.iter().rposition(super::phase::is_process) else {
        return (intermediate, Some(final_m));
    };
    if !has_err_or_abort(&final_m) && super::phase::only_updates(&final_m.segments) {
        intermediate.push(final_m);
        return (intermediate, None);
    }
    let mut segments = std::mem::take(&mut final_m.segments);
    let mut summary = final_m.clone();
    summary.tools.clear();
    summary.text.clear();
    if live_thinking && !segments[last_process + 1..].iter().any(is_visible) {
        final_m.segments = segments;
        summary.thinking.clear();
        summary.live_thinking = false;
        summary.usage = None;
        summary.merged_timestamps.clear();
    } else {
        summary.segments = segments.split_off(last_process + 1);
        summary.text = super::phase::joined_text(&summary.segments);
        final_m.segments = segments;
        final_m.tools.clear();
        final_m.text.clear();
        final_m.thinking.clear();
        final_m.live_thinking = false;
        final_m.usage = None;
        final_m.merged_timestamps.clear();
        (final_m.error_message, final_m.is_error) = (None, false);
    }
    intermediate.push(final_m);
    (intermediate, Some(summary))
}
