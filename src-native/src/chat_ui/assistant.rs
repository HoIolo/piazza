use std::collections::HashMap;

use cpui::Ui;

use super::{
    assistant_footer, error_block,
    exchange_tools::effective_segments,
    file_change_card,
    file_change_collect::FileChange,
    state::UiState,
    thinking, tool_group,
    types::{Message, ToolExec},
};
use crate::{markdown, skin};

pub enum AssistantAction {
    Fork,
    OpenReview,
}

enum GroupedSeg {
    Text(String),
    Tools(Vec<String>),
}

fn group_segments(msg: &Message) -> Vec<GroupedSeg> {
    let mut out: Vec<GroupedSeg> = Vec::new();
    for seg in effective_segments(msg) {
        if seg.kind == "text" && !seg.text.trim().is_empty() {
            out.push(GroupedSeg::Text(seg.text));
        } else if seg.kind == "toolCall" {
            if let Some(GroupedSeg::Tools(ids)) = out.last_mut() {
                ids.push(seg.id);
            } else {
                out.push(GroupedSeg::Tools(vec![seg.id]));
            }
        }
    }
    out
}

fn failure_text(msg: &Message) -> Option<String> {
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
    if msg.stop_reason.as_deref() == Some("error") {
        return Some("模型调用失败，pi 未给出原因".into());
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    msg: &Message,
    msg_key: &str,
    exchange_idx: usize,
    tools: &HashMap<String, ToolExec>,
    changes: &[FileChange],
    streaming: bool,
    thinking_active: bool,
    hide_footer: bool,
    forkable: bool,
) -> Option<AssistantAction> {
    let layout = skin::layout();
    let failure = failure_text(msg);
    let segments = if msg.is_error && msg.error_message.is_none() {
        Vec::new()
    } else {
        group_segments(msg)
    };
    let can_fold_think = thinking_active
        && matches!(segments.last(), Some(GroupedSeg::Tools(ids)) if ids.iter().any(|id| tools.contains_key(id)));
    let standalone_think = thinking_active && !can_fold_think && !msg.thinking.is_empty();
    let folded_think = can_fold_think.then_some(msg.thinking.as_str());
    let has_body =
        standalone_think || !segments.is_empty() || !changes.is_empty() || failure.is_some();
    if !has_body && (hide_footer || streaming) {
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
                thinking::render_active(ui, &msg.thinking);
            }
            let last_idx = segments.len().saturating_sub(1);
            for (idx, seg) in segments.iter().enumerate() {
                let is_last = idx == last_idx;
                match seg {
                    GroupedSeg::Text(text) => {
                        let caret = streaming && !thinking_active && is_last;
                        markdown::ui_with_state(ui, Some(state), text, caret);
                    }
                    GroupedSeg::Tools(ids) => {
                        let execs: Vec<&ToolExec> =
                            ids.iter().filter_map(|id| tools.get(id)).collect();
                        let gkey = format!("{msg_key}:g{idx}");
                        tool_group::render(
                            ui,
                            state,
                            &gkey,
                            &execs,
                            if is_last { folded_think } else { None },
                        );
                    }
                }
            }
            if file_change_card::render(ui, state, exchange_idx, changes) {
                action = Some(AssistantAction::OpenReview);
            }
            if let Some(err) = &failure {
                error_block::render(ui, err);
            }
            if !hide_footer
                && !streaming
                && assistant_footer::render(ui, state, msg, msg_key, forkable, time_opacity)
            {
                action = Some(AssistantAction::Fork);
            }
        });
    state.track_hover(ui, art.rect(), hover_key);
    action
}
