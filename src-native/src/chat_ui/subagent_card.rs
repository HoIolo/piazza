use std::f32::consts::FRAC_PI_2;

use cpui::{Color, CursorIcon, Font, IconName, Rect, Sizing, Ui};

use super::{
    motion::{self, ease, sweep_window},
    state::UiState,
    status_line::rotating_chevron,
    thinking,
    tool_format::tool_verb,
    tool_icons::{draw_subagent, render_tool_icon},
    tool_scroll,
    types::{SubagentMeta, SubagentStep, ToolExec},
};
use crate::{
    skin,
    skin_tokens::{fast_motion_factor, px},
};

pub fn is_subagent(tool: &ToolExec) -> bool {
    tool.subagent.is_some() || tool.name == "spawn_subagent"
}

pub fn role_badge_text(role: &str) -> &'static str {
    match role {
        "worker" => "实施",
        "review" => "审查",
        _ => "调研",
    }
}

fn role_full_name(role: &str) -> &'static str {
    match role {
        "worker" => "实施子代理",
        "review" => "审查子代理",
        _ => "调研子代理",
    }
}

pub fn format_duration(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1_000.0)
    } else {
        let secs = ms / 1_000;
        format!("{}m{}s", secs / 60, secs % 60)
    }
}

pub fn format_tokens(tokens: u64) -> String {
    if tokens >= 1_000_000 {
        format!("{:.1}M tok", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{:.1}k tok", tokens as f64 / 1_000.0)
    } else {
        format!("{tokens} tok")
    }
}

/// Resolves structured subagent metadata from live/persisted `details.subagent`, falling back
/// cleanly to `args_json` + `output` on frame 0 before the first streaming update arrives.
pub fn resolve_meta(exec: &ToolExec) -> SubagentMeta {
    let args = serde_json::from_str::<serde_json::Value>(&exec.args_json).ok();
    let arg_str = |key: &str| {
        args.as_ref()
            .and_then(|v| v.get(key))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let mut meta = exec.subagent.clone().unwrap_or_default();
    if meta.title.is_empty() {
        meta.title = arg_str("title")
            .or_else(|| (!exec.summary.is_empty()).then(|| exec.summary.clone()))
            .unwrap_or_else(|| "子代理任务".into());
    }
    if meta.role.is_empty() {
        meta.role = arg_str("role").unwrap_or_else(|| "explore".into());
    }
    if meta.task.is_empty() {
        meta.task = arg_str("task").unwrap_or_default();
    }
    if exec.running {
        meta.status = "running".into();
        if meta.current_action.is_empty() {
            meta.current_action = "正在启动子代理…".into();
        }
    } else if meta.status.is_empty() || meta.status == "running" {
        meta.status = if exec.is_error { "error" } else { "done" }.into();
    }
    if !exec.running && meta.summary.is_empty() && !exec.output.trim().is_empty() {
        meta.summary = exec.output.trim().to_owned();
    }
    if meta.step_count == 0 && !meta.steps.is_empty() {
        meta.step_count = meta.steps.len() as u32;
    }
    meta
}

/// Renders one or more adjacent subagent executions in Piazza's native card grammar.
pub fn render_run(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    key: &str,
    run: &[&ToolExec],
    folded_thinking: Option<&str>,
) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.column().w_fill().gap(6.0).children(|ui| {
        if run.len() > 1 {
            render_parallel_header(ui, run, colors.tertiary);
        }
        for exec in run {
            ui.key(&exec.id, |ui| render_card(ui, state, exec));
        }
        if let Some(thought) = folded_thinking {
            ui.row().w_fill().pt(layout.tiny).children(|ui| {
                thinking::render_active(ui, state, &format!("{key}:think"), thought);
            });
        }
    });
}

fn render_parallel_header(ui: &mut Ui<'_>, run: &[&ToolExec], fg: Color) {
    let total = run.len();
    let running = run.iter().filter(|e| e.running).count();
    let errors = run.iter().filter(|e| !e.running && e.is_error).count();
    let max_ms = run
        .iter()
        .filter_map(|e| e.subagent.as_ref().map(|m| m.duration_ms))
        .max()
        .unwrap_or(0);
    let label = if running > 0 {
        format!("并行子代理 · {running}/{total} 运行中")
    } else if errors > 0 {
        format!("并行子代理 · 共 {total} 个（{errors} 个出错）")
    } else if max_ms > 0 {
        format!("并行子代理 · {total} 个已完成 · {}", format_duration(max_ms))
    } else {
        format!("并行子代理 · {total} 个已完成")
    };
    ui.row()
        .w_fill()
        .px(2.0)
        .pb(1.0)
        .gap(6.0)
        .items_center()
        .children(|ui| {
            draw_subagent(ui, 14.0, fg);
            ui.text(label)
                .text_size(12.0)
                .font_medium()
                .text_color(fg);
        });
}

fn render_card(ui: &mut Ui<'_>, state: &mut UiState, exec: &ToolExec) {
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    let meta = resolve_meta(exec);
    let running = exec.running || meta.status == "running";
    let is_error = exec.is_error || meta.status == "error";
    let is_aborted = meta.status == "aborted";
    let expanded = state.expanded_tools.contains(&exec.id);
    let hover_key = format!("subagent:{}", exec.id);
    let hovered = state.is_hovered(&hover_key);
    let fast = fast_motion_factor();
    let hover_t = ui.animate_curve(("sub-hov", &exec.id), f32::from(hovered), fast, ease);
    let rotation = ui.animate_curve(("sub-rot", &exec.id), f32::from(expanded), 1.0, ease);
    let icon_fg = colors.secondary.mix(colors.primary, hover_t);
    let mut toggle = false;

    motion::rise_in(ui, ("subcard", &exec.id), |ui| {
        ui.column()
            .w_fill()
            .rounded(layout.card)
            .border(1, colors.border)
            .bg(colors.surface)
            .children(|ui| {
                toggle = render_header(
                    ui,
                    state,
                    &hover_key,
                    &meta,
                    running,
                    is_error,
                    is_aborted,
                    expanded,
                    icon_fg,
                    rotation,
                );
                let show_live = running && !expanded && !meta.current_action.is_empty();
                ui.reveal_height(
                    ("sub-live", &exec.id),
                    show_live,
                    motion::ease,
                    |ui| render_live_strip(ui, &meta),
                );
                ui.reveal_height(
                    ("sub-detail", &exec.id),
                    expanded,
                    motion::ease,
                    |ui| render_body(ui, state, exec, &meta, running, is_error, is_aborted),
                );
            });
    });

    if toggle && !state.expanded_tools.remove(&exec.id) {
        state.expanded_tools.insert(exec.id.clone());
    }
}

#[allow(clippy::too_many_arguments)]
fn render_header(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    hover_key: &str,
    meta: &SubagentMeta,
    running: bool,
    is_error: bool,
    is_aborted: bool,
    expanded: bool,
    icon_fg: Color,
    rotation: f32,
) -> bool {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let role_tag = role_badge_text(&meta.role);
    let telemetry = header_telemetry(meta, running);
    let a11y = format!("{} {} {}", role_tag, meta.title, telemetry);
    let (_, head) = ui
        .row()
        .w_fill()
        .min_h(38.0)
        .px(12.0)
        .py(7.0)
        .gap(8.0)
        .rounded(skin::layout().card)
        .items_center()
        .hover(|s| s.bg(colors.hover))
        .as_button(a11y, Some(expanded))
        .children_with_response(|ui| {
            draw_subagent(ui, 15.0, icon_fg);
            ui.row()
                .px(6.0)
                .py(1.0)
                .rounded(5.0)
                .border(1, colors.border_subtle)
                .children(|ui| {
                    ui.text(role_tag)
                        .text_size(11.0)
                        .font_medium()
                        .text_color(colors.tertiary)
                        .no_shrink();
                });
            let title_w = ui.text_width(Font::ui(13.5), &meta.title);
            let title_sweep = if running {
                sweep_window(ui, title_w.min(360.0))
            } else {
                None
            };
            {
                let title_node = ui
                    .text(&meta.title)
                    .text_size(13.5)
                    .font_medium()
                    .text_color(colors.primary)
                    .truncate()
                    .w_fill();
                if let Some((center, spread)) = title_sweep {
                    let tint = colors
                        .tertiary
                        .mix(colors.primary, if dark { 0.92 } else { 0.95 });
                    title_node.text_sweep(center, spread, tint);
                }
            }
            if !telemetry.is_empty() {
                ui.text(telemetry)
                    .text_size(11.5)
                    .text_color(colors.tertiary)
                    .no_shrink();
            }
            if running {
                ui.spinner().size(12.0);
            } else if is_error {
                ui.icon(IconName::Alert)
                    .size(13)
                    .text_color(colors.diff_del)
                    .passive();
            } else if is_aborted {
                ui.text("已中止")
                    .text_size(11.5)
                    .text_color(colors.tertiary)
                    .no_shrink();
            } else {
                ui.icon(IconName::Check)
                    .size(13)
                    .text_color(colors.diff_add)
                    .passive();
            }
            ui.row().w(12.0).center().children(|ui| {
                rotating_chevron(ui, 12.0, rotation * FRAC_PI_2, icon_fg);
            });
        });
    if head.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if head.hovered() || head.focus_ring() > 0.0 {
        state.next_hovered.insert(hover_key.into());
    }
    head.clicked()
}

fn header_telemetry(meta: &SubagentMeta, running: bool) -> String {
    let mut parts = Vec::new();
    if meta.step_count > 0 {
        parts.push(format!("{} 步", meta.step_count));
    }
    if meta.duration_ms > 0 {
        parts.push(format_duration(meta.duration_ms));
    }
    if !running && meta.tokens > 0 {
        parts.push(format_tokens(meta.tokens));
    }
    parts.join(" · ")
}

fn render_live_strip(ui: &mut Ui<'_>, meta: &SubagentMeta) {
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    let active_tool = meta
        .steps
        .iter()
        .rev()
        .find(|s| s.running)
        .or_else(|| meta.steps.last())
        .map(|s| s.tool.as_str())
        .unwrap_or("spawn_subagent");
    super::divider(ui, colors.border_subtle);
    ui.row().w_fill().px(8.0).py(6.0).children(|ui| {
        ui.row()
            .w_fill()
            .px(8.0)
            .py(5.0)
            .gap(7.0)
            .rounded(layout.item_radius)
            .bg(colors.code)
            .items_center()
            .children(|ui| {
                render_tool_icon(ui, active_tool, 13.0, colors.tertiary);
                let w = ui.text_width(Font::ui(12.0), &meta.current_action).min(480.0);
                let sweep = sweep_window(ui, w);
                {
                    let line = ui
                        .text(&meta.current_action)
                        .text_size(12.0)
                        .text_color(colors.tertiary)
                        .truncate()
                        .w_fill();
                    if let Some((center, spread)) = sweep {
                        let tint = colors.primary.alpha(if dark { 0.88 } else { 0.92 });
                        line.text_sweep(center, spread, tint);
                    }
                }
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn render_body(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    exec: &ToolExec,
    meta: &SubagentMeta,
    running: bool,
    is_error: bool,
    is_aborted: bool,
) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    super::divider(ui, colors.border_subtle);
    ui.column()
        .w_fill()
        .p(12.0)
        .gap(10.0)
        .children(|ui| {
            if !meta.task.is_empty() {
                ui.column().w_fill().gap(3.0).children(|ui| {
                    ui.text("任务")
                        .text_size(11.5)
                        .font_medium()
                        .text_color(colors.tertiary);
                    ui.text(&meta.task)
                        .text_size(12.5)
                        .text_color(colors.secondary)
                        .w_fill()
                        .selectable();
                });
            }
            if !meta.steps.is_empty() {
                render_steps_section(ui, &meta.steps, meta.step_count);
            }
            let result_text = if !exec.output.trim().is_empty() {
                exec.output.trim()
            } else {
                meta.summary.trim()
            };
            if !running && !result_text.is_empty() {
                ui.column().w_fill().gap(4.0).children(|ui| {
                    ui.text(if is_error { "错误信息" } else { "返回结论" })
                        .text_size(11.5)
                        .font_medium()
                        .text_color(if is_error {
                            colors.error
                        } else {
                            colors.tertiary
                        });
                    ui.column()
                        .w_fill()
                        .rounded(layout.item_radius)
                        .border(1, colors.border_subtle)
                        .bg(colors.code)
                        .children(|ui| {
                            ui.stack().w_fill().children(|ui| {
                                let (_, scroll) = ui
                                    .scroll()
                                    .w_fill()
                                    .max_h(168.0)
                                    .px(10.0)
                                    .py(8.0)
                                    .children_with_response(|ui| {
                                        if is_error {
                                            ui.text(result_text)
                                                .text_size(px("fs-desc"))
                                                .text_color(colors.error)
                                                .w_fill()
                                                .selectable();
                                        } else {
                                            crate::markdown::ui_streaming(
                                                ui,
                                                Some(state),
                                                None,
                                                result_text,
                                                false,
                                            );
                                        }
                                    });
                                tool_scroll::fade_edges_in_stack(
                                    ui,
                                    &scroll,
                                    layout.medium,
                                    colors.code,
                                    1.0,
                                );
                            });
                        });
                });
            }
            render_footer(ui, meta, running, is_error, is_aborted);
        });
}

fn render_steps_section(ui: &mut Ui<'_>, steps: &[SubagentStep], total_steps: u32) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let heading = if total_steps > steps.len() as u32 {
        format!("执行步骤（最近 {} / 共 {} 步）", steps.len(), total_steps)
    } else {
        format!("执行步骤（{} 步）", steps.len())
    };
    ui.column().w_fill().gap(5.0).children(|ui| {
        ui.text(heading)
            .text_size(11.5)
            .font_medium()
            .text_color(colors.tertiary);
        ui.row().w_fill().pl(4.0).children(|ui| {
            ui.canvas(1.0, Sizing::FILL).passive().paint(move |p| {
                p.rect(Rect::new(0.0, 0.0, 1.0, p.size().1), colors.border);
            });
            ui.stack().w_fill().children(|ui| {
                let (_, scroll) = ui
                    .scroll()
                    .w_fill()
                    .max_h(164.0)
                    .pl(10.0)
                    .gap(4.0)
                    .children_with_response(|ui| {
                        for step in steps {
                            render_step_row(ui, step);
                        }
                    });
                tool_scroll::fade_edges_in_stack(
                    ui,
                    &scroll,
                    layout.medium,
                    colors.surface,
                    0.0,
                );
            });
        });
    });
}

fn render_step_row(ui: &mut Ui<'_>, step: &SubagentStep) {
    let colors = skin::palette(ui.theme().is_dark());
    let fg = if step.is_error {
        colors.diff_del
    } else if step.running {
        colors.primary
    } else {
        colors.secondary
    };
    ui.row()
        .w_fill()
        .min_h(22.0)
        .gap(7.0)
        .items_center()
        .children(|ui| {
            render_tool_icon(ui, &step.tool, 13.0, if step.is_error { fg } else { colors.tertiary });
            ui.text(tool_verb(&step.tool, step.running))
                .text_size(12.0)
                .text_color(fg)
                .no_shrink();
            if !step.summary.is_empty() {
                ui.text(&step.summary)
                    .mono()
                    .text_size(11.5)
                    .text_color(colors.tertiary)
                    .truncate()
                    .w_fill();
            } else {
                ui.spacer();
            }
            if step.running {
                ui.spinner().size(10.0);
            } else if step.is_error {
                ui.icon(IconName::Alert)
                    .size(12)
                    .text_color(colors.diff_del)
                    .passive();
            } else if let Some(ms) = step.duration_ms.filter(|&d| d > 0) {
                ui.text(format_duration(ms))
                    .mono()
                    .text_size(11.0)
                    .text_color(colors.tertiary)
                    .no_shrink();
            }
        });
}

fn render_footer(
    ui: &mut Ui<'_>,
    meta: &SubagentMeta,
    running: bool,
    is_error: bool,
    is_aborted: bool,
) {
    let colors = skin::palette(ui.theme().is_dark());
    let left = if meta.model.is_empty() {
        role_full_name(&meta.role).to_owned()
    } else {
        format!("{} · {}", role_full_name(&meta.role), meta.model)
    };
    let status_fg = if is_error {
        colors.error
    } else {
        colors.tertiary
    };
    let status = if running {
        "执行中"
    } else if is_error {
        "执行失败"
    } else if is_aborted {
        "已中止"
    } else {
        "执行完成"
    };
    ui.row()
        .w_fill()
        .pt(2.0)
        .items_center()
        .children(|ui| {
            ui.text(left)
                .text_size(px("fs-code"))
                .text_color(colors.tertiary);
            ui.spacer();
            ui.row().gap(8.0).items_center().children(|ui| {
                if meta.tokens > 0 {
                    ui.text(format_tokens(meta.tokens))
                        .mono()
                        .text_size(px("fs-code"))
                        .text_color(colors.tertiary);
                }
                ui.text(status)
                    .text_size(px("fs-code"))
                    .text_color(status_fg);
            });
        });
}
