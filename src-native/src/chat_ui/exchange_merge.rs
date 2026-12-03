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
        let keep_open = active || paused || aborted;
        let busy = active || compacting;
        let responded = has_process
            || self
                .final_msg
                .as_ref()
                .is_some_and(|m| !effective_segments(m).is_empty() || !m.thinking.is_empty());
        ExchangeMeta {
            has_process,
            keep_open,
            responded,
            show_status: has_process || busy || self.duration_ms.is_some(),
            status_duration: if busy {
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

/// Exact port of React `mergeToolRounds.ts`: merges adjacent tool-only rounds
/// (ignoring whitespace-only text blocks) and trailing thinking-only rounds.
pub fn merge_tool_rounds(messages: &[Message], live_thinking: bool) -> Vec<Message> {
    let mut result: Vec<Message> = Vec::new();
    let mut can_merge_prev = false;
    let last_idx = messages.len().saturating_sub(1);
    for (idx, msg) in messages.iter().enumerate() {
        if msg.role == "bashExecution" || msg.role == "user" {
            can_merge_prev = false;
            continue;
        }
        if msg.role != "assistant" {
            continue;
        }
        let segs = effective_segments(msg);
        let vis: Vec<&MessageSegment> = segs.iter().filter(|s| is_visible(s)).collect();
        let only_tools = !vis.is_empty() && vis.iter().all(|s| s.kind == "toolCall");
        let thinking_only = live_thinking
            && idx == last_idx
            && !has_err_or_abort(msg)
            && vis.is_empty()
            && !msg.thinking.is_empty();
        if can_merge_prev && (only_tools || thinking_only) {
            if let Some(prev) = result.last_mut() {
                prev.segments = [effective_segments(prev), segs].concat();
                prev.tools.clear();
                prev.completed_at = msg.completed_at.clone().or(prev.completed_at.take());
                prev.timestamp = prev.timestamp.or(msg.timestamp);
                prev.stop_reason = msg.stop_reason.clone().or(prev.stop_reason.take());
                prev.error_message = msg.error_message.clone().or(prev.error_message.take());
                prev.is_error |= msg.is_error;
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
    let Some(final_m) = final_msg else {
        return (intermediate, None);
    };
    let segs = effective_segments(&final_m);
    let Some(last_tool) = segs.iter().rposition(|s| s.kind == "toolCall") else {
        return (intermediate, Some(final_m));
    };
    let rest: Vec<MessageSegment> = segs[last_tool + 1..].to_vec();
    let has_visible_rest = rest.iter().any(is_visible);
    if live_thinking && !has_visible_rest {
        let mut empty_final = final_m.clone();
        (
            empty_final.segments.clear(),
            empty_final.tools.clear(),
            empty_final.text.clear(),
            empty_final.thinking.clear(),
        );
        intermediate.push(final_m);
        return (intermediate, Some(empty_final));
    }
    let mut process_part = final_m.clone();
    process_part.segments = segs[..=last_tool].to_vec();
    (
        process_part.tools.clear(),
        process_part.text.clear(),
        process_part.thinking.clear(),
    );
    (process_part.error_message, process_part.is_error) = (None, false);
    let mut summary_part = final_m;
    summary_part.text = rest
        .iter()
        .filter(|s| s.kind == "text")
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    (summary_part.segments, summary_part.tools) = (rest, Vec::new());
    intermediate.push(process_part);
    (intermediate, Some(summary_part))
}
