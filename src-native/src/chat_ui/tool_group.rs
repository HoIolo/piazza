use cpui::{Rect, Sizing, Ui};

use super::{
    state::UiState,
    thinking, tool_block,
    tool_format::{integration_summary, summarize_group, tool_verb},
    tool_row::{self, Activity},
    tool_scroll,
    types::ToolExec,
};
use crate::skin;

pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    group_key: &str,
    execs: &[&ToolExec],
    folded_thinking: Option<&str>,
) {
    let Some(last) = execs.last() else {
        return;
    };
    if execs.len() == 1 && folded_thinking.is_none() {
        tool_block::render(ui, state, execs[0]);
        return;
    }
    let expanded = state.expanded_groups.contains(group_key);
    let active = execs.iter().copied().find(|exec| exec.running);
    let thinking_only = active.is_none() && folded_thinking.is_some();
    let (title, arg, failed) = summary(execs, active, thinking_only);
    let key = format!("tool-group:{group_key}");
    let mut toggle = false;
    ui.column().w_fill().children(|ui| {
        toggle = tool_row::render(
            ui,
            state,
            Activity {
                key: &key,
                icon: (!thinking_only).then_some(last.name.as_str()),
                title: &title,
                arg,
                failed,
                error_icon: false,
                running: active.is_some() || thinking_only,
                open: expanded,
            },
        );
        ui.reveal_height(
            ("tool-group-list", group_key),
            expanded,
            super::motion::ease,
            |ui| {
                render_list(ui, state, execs, folded_thinking);
            },
        );
    });
    if toggle && !state.expanded_groups.remove(group_key) {
        state.expanded_groups.insert(group_key.to_owned());
    }
}

fn summary<'a>(
    execs: &[&'a ToolExec],
    active: Option<&'a ToolExec>,
    thinking_only: bool,
) -> (String, &'a str, usize) {
    if let Some(active) = active {
        return (tool_verb(&active.name, true), &active.summary, 0);
    }
    if thinking_only {
        return ("正在思考".into(), "", 0);
    }
    let names: Vec<_> = execs.iter().map(|exec| exec.name.as_str()).collect();
    let title = integration_summary(&names).unwrap_or_else(|| summarize_group(&names));
    let failed = execs.iter().filter(|exec| exec.is_error).count();
    (title, "", failed)
}

fn render_list(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    execs: &[&ToolExec],
    folded_thinking: Option<&str>,
) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let max_height = (ui.window_size().1 * 0.4).min(264.0);
    ui.row().w_fill().pt(layout.tiny).pl(5.0).children(|ui| {
        ui.canvas(1.0, Sizing::FILL).passive().paint(move |p| {
            let (_, h) = p.size();
            p.rect(Rect::new(0.0, 0.0, 1.0, h), colors.border);
        });
        let (_, scroll) = ui
            .scroll()
            .w_fill()
            .max_h(max_height)
            .pl(layout.medium)
            .gap(layout.grouped_gap)
            .children_with_response(|ui| {
                for exec in execs {
                    ui.key(&exec.id, |ui| tool_block::render(ui, state, exec));
                }
                if let Some(thought) = folded_thinking {
                    thinking::render_active(ui, thought);
                }
            });
        tool_scroll::fade_edges(ui, &scroll, layout.gutter, colors.canvas);
    });
}
