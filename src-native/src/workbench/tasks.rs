use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use cpui::{Color, CursorIcon, IconName, Rect, Sizing, Ui};

use super::{attention_card::action_chip, chrome, portraits, service::Action, task_actions};
use crate::{
    composer_slider, form_controls, markdown,
    orchestration::{
        model::{
            Changes, Check, CheckStatus, Outcome, RunSnapshot, TaskAccess, TaskSnapshot, TaskStatus,
        },
        profiles::AgentProfile,
    },
    skin,
};

pub struct TaskViewState<'a> {
    pub drafts: &'a mut HashMap<i64, String>,
    pub expanded: &'a mut HashSet<i64>,
    pub collapsed: &'a mut HashSet<i64>,
    pub target: &'a mut Option<i64>,
    pub default_expanded: bool,
}

pub fn ui(
    run: &RunSnapshot,
    profiles: &[AgentProfile],
    state: &mut TaskViewState<'_>,
    ui: &mut Ui<'_>,
    busy: bool,
) -> Option<Action> {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let card_bg = if dark {
        colors.agent_panel
    } else {
        colors.surface
    };
    let total = run.tasks.len();
    let done = run
        .tasks
        .iter()
        .filter(|t| matches!(t.status, TaskStatus::Succeeded | TaskStatus::AwaitingReview))
        .count();
    let running = run
        .tasks
        .iter()
        .any(|t| matches!(t.status, TaskStatus::Running | TaskStatus::Verifying));
    let has_pending_approval = run
        .tasks
        .iter()
        .any(|t| matches!(t.status, TaskStatus::Draft | TaskStatus::AwaitingApproval));
    let target_frac = if total == 0 {
        0.0
    } else {
        done as f32 / total as f32
    };
    let smooth_frac = ui.animate(("run-prog", run.id), target_frac);
    let mut selected = None;

    ui.key(run.id, |ui| {
        ui.column()
            .w_fill()
            .min_w(0.0)
            .rounded(12.0)
            .border(1, colors.border)
            .bg(card_bg)
            .gap(0.0)
            .children(|ui| {
                // Compact calm header
                ui.column()
                    .w_fill()
                    .px(14.0)
                    .py(10.0)
                    .gap(8.0)
                    .children(|ui| {
                        ui.row().w_fill().items_center().gap(8.0).children(|ui| {
                            if running {
                                ui.spinner().size(12.0);
                            } else if total > 0 && done == total {
                                ui.icon(IconName::Check)
                                    .size(13)
                                    .text_color(colors.diff_add)
                                    .passive();
                            } else {
                                chrome::status_dot(ui, colors.agent_accent, false);
                            }
                            ui.text(&run.goal)
                                .text_size(13.0)
                                .font_medium()
                                .text_color(colors.primary)
                                .truncate()
                                .w_fill();
                            ui.text(format!("{done}/{total} 已完成"))
                                .text_size(11.5)
                                .text_color(if total > 0 && done == total {
                                    colors.diff_add
                                } else {
                                    colors.tertiary
                                })
                                .no_shrink();
                        });

                        if running || (total > 1 && done < total) {
                            chrome::progress_bar(
                                ui,
                                smooth_frac,
                                3.0,
                                colors.agent_accent,
                                colors.agent_scout,
                            );
                        }

                        if has_pending_approval {
                            ui.row()
                                .w_fill()
                                .px(10.0)
                                .py(7.0)
                                .gap(10.0)
                                .items_center()
                                .rounded(8.0)
                                .bg(colors.agent_tint)
                                .children(|ui| {
                                    ui.text("有待确认的修改任务，批准后在隔离副本执行")
                                        .text_size(12.0)
                                        .text_color(colors.primary)
                                        .w_fill();
                                    if action_chip(
                                        ui,
                                        Some(IconName::Check),
                                        "全部批准",
                                        colors.agent_accent,
                                        colors.agent_accent.alpha(if dark { 0.20 } else { 0.12 }),
                                        true,
                                        busy,
                                    ) {
                                        selected = Some(Action::Approve(run.id));
                                    }
                                });
                        }
                    });

                // Task list rows (collapsible 1-line summary by default)
                for task in &run.tasks {
                    let divider_col = colors.border_subtle;
                    ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
                        p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), divider_col);
                    });
                    ui.key(task.id, |ui| {
                        if let Some(a) = task_row(run.id, task, profiles, state, ui, busy) {
                            selected = Some(a);
                        }
                    });
                }
            });
    });
    selected
}

fn task_row(
    run: i64,
    task: &TaskSnapshot,
    profiles: &[AgentProfile],
    state: &mut TaskViewState<'_>,
    ui: &mut Ui<'_>,
    busy: bool,
) -> Option<Action> {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let amber = chrome::amber_accent(dark);
    let needs_inline_decision = matches!(
        task.status,
        TaskStatus::AwaitingApproval
            | TaskStatus::AwaitingAnswer
            | TaskStatus::WatchdogPaused
            | TaskStatus::Failed
    );
    let is_expanded = if state.default_expanded || needs_inline_decision {
        !state.collapsed.contains(&task.id)
    } else {
        state.expanded.contains(&task.id)
    };
    let targeted = *state.target == Some(task.id);
    let (status_label, status_color) = chrome::status_style(&task.status, &colors);
    let access_label = match task.input.access {
        TaskAccess::ReadOnly => "只读",
        TaskAccess::WorkspaceCopy => "隔离修改",
    };
    let mut action = None;

    ui.column()
        .w_fill()
        .min_w(0.0)
        .bg(if targeted {
            colors.agent_tint.alpha(0.45)
        } else {
            colors.surface.alpha(0.0)
        })
        .children(|ui| {
            // Single-line compact header (clickable to toggle detail)
            let (_, header) = ui
                .row()
                .w_fill()
                .px(14.0)
                .py(9.5)
                .gap(8.0)
                .items_center()
                .hover(|s| s.bg(colors.hover))
                .children_with_response(|ui| {
                    let matched_profile = task
                        .input
                        .agent_id
                        .as_deref()
                        .and_then(|aid| profiles.iter().find(|p| p.id == aid));
                    portraits::circle_for_profile(
                        ui,
                        matched_profile,
                        task.input.agent_id.as_deref(),
                        &task.input.access,
                        22.0,
                    );
                    if let Some(agent_id) = &task.input.agent_id {
                        chrome::tactical_tag(
                            ui,
                            &format!("@{agent_id}"),
                            colors.agent_accent,
                            colors.agent_tint,
                        );
                    }
                    ui.text(&task.input.title)
                        .text_size(13.0)
                        .font_medium()
                        .text_color(colors.primary)
                        .truncate()
                        .w_fill();
                    if let Some(lvl) = task.input.thinking_level.as_deref() {
                        let lbl = composer_slider::thinking_label(lvl);
                        if !lbl.is_empty() {
                            chrome::tactical_tag(
                                ui,
                                &format!("思考·{lbl}"),
                                colors.secondary,
                                colors.agent_canvas,
                            );
                        }
                    }
                    if let Some(progress) = &task.progress {
                        if matches!(task.status, TaskStatus::Running | TaskStatus::Verifying) {
                            let step_text = if progress.step > 0 {
                                format!("第 {} 步", progress.step)
                            } else {
                                "执行中".into()
                            };
                            ui.text(step_text)
                                .text_size(11.5)
                                .text_color(colors.tertiary)
                                .no_shrink();
                        }
                    }
                    status_glyph(ui, &task.status, status_color);
                    ui.text(status_label)
                        .text_size(11.5)
                        .font_medium()
                        .text_color(status_color)
                        .no_shrink();
                    ui.icon(if is_expanded {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    })
                    .size(13)
                    .text_color(colors.tertiary)
                    .passive();
                });
            if header.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if header.clicked() {
                if state.default_expanded || needs_inline_decision {
                    if !state.collapsed.insert(task.id) {
                        state.collapsed.remove(&task.id);
                    }
                } else if !state.expanded.insert(task.id) {
                    state.expanded.remove(&task.id);
                }
            }

            // Expandable detail body (full card width, zero wasted indent)
            if is_expanded {
                ui.column()
                    .w_fill()
                    .min_w(0.0)
                    .px(14.0)
                    .pb(12.0)
                    .pt(2.0)
                    .gap(9.0)
                    .children(|ui| {
                        // Subtle metadata line
                        ui.flow().w_fill().items_center().gap(8.0).children(|ui| {
                            ui.text(format!("#{} · {access_label}", task.id))
                                .text_size(11.5)
                                .text_color(colors.tertiary)
                                .no_shrink();
                            if task.attempt > 1 {
                                ui.text(format!("第 {} 轮", task.attempt))
                                    .text_size(11.5)
                                    .text_color(colors.tertiary)
                                    .no_shrink();
                            }
                            if task.watchdog_nudges > 0 {
                                chrome::tactical_tag(
                                    ui,
                                    &format!("自动纠偏 ×{}", task.watchdog_nudges),
                                    amber,
                                    amber.alpha(if dark { 0.16 } else { 0.10 }),
                                );
                            }
                            if let Some(applied) = &task.applied_ref {
                                let label = if applied == "workspace" {
                                    "已应用到工作区".to_owned()
                                } else {
                                    format!("已提交 {}", applied.trim_start_matches("branch:"))
                                };
                                chrome::tactical_tag(
                                    ui,
                                    &label,
                                    colors.diff_add,
                                    colors.diff_add.alpha(if dark { 0.16 } else { 0.10 }),
                                );
                            }
                        });

                        // Live step telemetry while running
                        if let Some(progress) = &task.progress {
                            if matches!(task.status, TaskStatus::Running | TaskStatus::Verifying) {
                                ui.row()
                                    .w_fill()
                                    .px(10.0)
                                    .py(6.5)
                                    .gap(7.0)
                                    .items_center()
                                    .rounded(8.0)
                                    .bg(colors.agent_canvas)
                                    .children(|ui| {
                                        ui.spinner().size(10.5);
                                        ui.text(&progress.summary)
                                            .text_size(12.0)
                                            .text_color(colors.secondary)
                                            .truncate()
                                            .w_fill();
                                    });
                            }
                        }

                        // Instruction preview while pending/running (or no report yet)
                        let has_report = task
                            .outcome
                            .as_ref()
                            .and_then(|o| o.report())
                            .is_some_and(|r| !r.text.trim().is_empty());
                        if !has_report && !task.input.instruction.trim().is_empty() {
                            ui.text(&task.input.instruction)
                                .w_fill()
                                .text_size(12.5)
                                .text_color(colors.secondary);
                        }

                        // Inline ask_human interactive box
                        if let Some(Outcome::AwaitingAnswer { question, .. }) = &task.outcome {
                            if task.status == TaskStatus::AwaitingAnswer {
                                ui.column()
                                    .w_fill()
                                    .min_w(0.0)
                                    .p(11.0)
                                    .gap(8.0)
                                    .rounded(9.0)
                                    .bg(amber.alpha(if dark { 0.12 } else { 0.07 }))
                                    .border(1, amber.alpha(0.30))
                                    .children(|ui| {
                                        ui.text(&question.question)
                                            .text_size(13.0)
                                            .font_medium()
                                            .text_color(colors.primary)
                                            .w_fill();
                                        if !question.options.is_empty() {
                                            ui.flow().w_fill().gap(6.0).children(|ui| {
                                                for opt in &question.options {
                                                    if action_chip(
                                                        ui,
                                                        None,
                                                        opt,
                                                        amber,
                                                        amber.alpha(if dark { 0.20 } else { 0.12 }),
                                                        true,
                                                        busy,
                                                    ) {
                                                        action = Some(Action::AnswerTask(
                                                            run,
                                                            task.id,
                                                            opt.clone(),
                                                        ));
                                                    }
                                                }
                                            });
                                        }
                                        let draft = state.drafts.entry(task.id).or_default();
                                        let mut send_now = false;
                                        ui.row().w_fill().min_w(0.0).gap(6.0).items_center().children(
                                            |ui| {
                                                ui.column().fill().min_w(0.0).children(|ui| {
                                                    let resp = form_controls::text_input(ui, draft)
                                                        .compact()
                                                        .placeholder("输入回复，回车恢复执行…")
                                                        .disabled(busy)
                                                        .show();
                                                    if resp.submitted() && !draft.trim().is_empty() {
                                                        send_now = true;
                                                    }
                                                });
                                                if action_chip(
                                                    ui,
                                                    None,
                                                    "回复",
                                                    colors.agent_accent,
                                                    colors.agent_tint,
                                                    true,
                                                    busy || draft.trim().is_empty(),
                                                ) {
                                                    send_now = true;
                                                }
                                            },
                                        );
                                        if send_now {
                                            let text = std::mem::take(draft);
                                            action = Some(Action::AnswerTask(run, task.id, text));
                                        }
                                    });
                            }
                        }

                        // Inline Watchdog pause callout (with direct reply + one-click resume)
                        if let Some(Outcome::WatchdogPaused {
                            reason, suggestion, ..
                        }) = &task.outcome
                        {
                            if task.status == TaskStatus::WatchdogPaused {
                                ui.column()
                                    .w_fill()
                                    .min_w(0.0)
                                    .p(11.0)
                                    .gap(8.0)
                                    .rounded(9.0)
                                    .bg(colors.danger_surface)
                                    .border(1, colors.error.alpha(0.24))
                                    .children(|ui| {
                                        ui.row().w_fill().gap(6.0).items_start().children(|ui| {
                                            ui.column().pt(2.0).children(|ui| {
                                                ui.icon(IconName::Alert)
                                                    .size(13)
                                                    .text_color(colors.error)
                                                    .passive();
                                            });
                                            ui.text(format!("已暂停：{reason}"))
                                                .text_size(12.5)
                                                .font_medium()
                                                .text_color(colors.danger_text)
                                                .w_fill();
                                        });
                                        if !suggestion.trim().is_empty() {
                                            ui.text(format!("建议：{suggestion}"))
                                                .text_size(12.0)
                                                .text_color(colors.secondary)
                                                .w_fill();
                                        }
                                        let draft = state.drafts.entry(task.id).or_default();
                                        let mut send_now = false;
                                        ui.row().w_fill().min_w(0.0).gap(6.0).items_center().children(
                                            |ui| {
                                                ui.column().fill().min_w(0.0).children(|ui| {
                                                    let resp = form_controls::text_input(ui, draft)
                                                        .compact()
                                                        .placeholder("补充调整说明，回车恢复…")
                                                        .disabled(busy)
                                                        .show();
                                                    if resp.submitted() && !draft.trim().is_empty() {
                                                        send_now = true;
                                                    }
                                                });
                                                if action_chip(
                                                    ui,
                                                    None,
                                                    "发送",
                                                    colors.agent_accent,
                                                    colors.agent_tint,
                                                    true,
                                                    busy || draft.trim().is_empty(),
                                                ) {
                                                    send_now = true;
                                                }
                                            },
                                        );
                                        if send_now {
                                            let text = std::mem::take(draft);
                                            action = Some(Action::AnswerTask(run, task.id, text));
                                        }
                                        if action.is_none() && !suggestion.trim().is_empty() {
                                            ui.flow().w_fill().gap(6.0).children(|ui| {
                                                if action_chip(
                                                    ui,
                                                    Some(IconName::Refresh),
                                                    "按建议继续",
                                                    colors.agent_accent,
                                                    colors.agent_tint,
                                                    true,
                                                    busy,
                                                ) {
                                                    action = Some(Action::AnswerTask(
                                                        run,
                                                        task.id,
                                                        format!("请按以下建议调整并继续：{suggestion}"),
                                                    ));
                                                }
                                            });
                                        }
                                    });
                            }
                        }

                        // Failure callout
                        if let Some(Outcome::Failed { error }) = &task.outcome {
                            ui.row()
                                .w_fill()
                                .px(11.0)
                                .py(8.0)
                                .gap(8.0)
                                .items_start()
                                .rounded(8.0)
                                .bg(colors.danger_surface)
                                .children(|ui| {
                                    ui.column().pt(2.0).children(|ui| {
                                        ui.icon(IconName::Alert)
                                            .size(13)
                                            .text_color(colors.error)
                                            .passive();
                                    });
                                    ui.text(error)
                                        .w_fill()
                                        .text_size(12.5)
                                        .text_color(colors.danger_text)
                                        .selectable();
                                });
                        }

                        // Markdown Report + Changes
                        if let Some(report) = task.outcome.as_ref().and_then(|o| o.report()) {
                            if !report.text.trim().is_empty() {
                                markdown::ui(ui, &report.text);
                            }
                            if let Some(changes) = &report.changes {
                                render_changes(ui, changes);
                            }
                        }

                        // Compact recent activity log (keeps Watchdog nudges/answers inspectable here!)
                        if !task.events.is_empty() {
                            ui.column()
                                .w_fill()
                                .px(10.0)
                                .py(8.0)
                                .gap(5.0)
                                .rounded(8.0)
                                .bg(colors.agent_canvas)
                                .children(|ui| {
                                    ui.text("执行记录")
                                        .text_size(11.0)
                                        .font_medium()
                                        .text_color(colors.tertiary);
                                    for ev in task.events.iter().rev().take(5).rev() {
                                        ui.row().w_fill().gap(6.0).items_start().children(|ui| {
                                            ui.text(event_short_label(&ev.kind))
                                                .text_size(11.0)
                                                .font_medium()
                                                .text_color(colors.tertiary)
                                                .no_shrink();
                                            ui.text(&ev.summary)
                                                .text_size(11.5)
                                                .text_color(colors.secondary)
                                                .w_fill();
                                        });
                                    }
                                });
                        }

                        // Action controls
                        if action.is_none() {
                            action = task_actions::action_row(run, task, ui, busy, state.target);
                        }
                    });
            }
        });
    action
}

fn status_glyph(ui: &mut Ui<'_>, status: &TaskStatus, color: Color) {
    match status {
        TaskStatus::Running | TaskStatus::Verifying | TaskStatus::Cancelling => {
            ui.spinner().size(12.0);
        }
        TaskStatus::Succeeded => {
            ui.icon(IconName::Check).size(13).text_color(color).passive();
        }
        TaskStatus::WatchdogPaused | TaskStatus::Failed => {
            ui.icon(IconName::Alert).size(13).text_color(color).passive();
        }
        _ => {
            let glow = matches!(
                status,
                TaskStatus::AwaitingApproval
                    | TaskStatus::AwaitingAnswer
                    | TaskStatus::AwaitingReview
            );
            chrome::status_dot(ui, color, glow);
        }
    }
}

fn event_short_label(kind: &str) -> &'static str {
    match kind {
        "mandate" => "权限",
        "progress" => "进度",
        "tool_error" => "报错",
        "question" => "提问",
        "answer" => "回复",
        "watchdog_nudge" => "纠偏",
        "watchdog_pause" => "暂停",
        "watchdog_ok" => "巡检",
        "verify" => "校验",
        "applied" => "落地",
        "trigger" => "触发",
        _ => "记录",
    }
}

pub(super) fn render_changes(ui: &mut Ui<'_>, changes: &Changes) {
    if changes.files.is_empty() && changes.checks.is_empty() {
        return;
    }
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let tag_bg = if dark {
        Color::hex(0xffffff).alpha(0.06)
    } else {
        Color::hex(0x0f172a).alpha(0.04)
    };
    ui.column().w_fill().gap(6.0).pt(2.0).children(|ui| {
        if !changes.files.is_empty() {
            ui.flow().w_fill().gap(6.0).items_center().children(|ui| {
                ui.row().gap(4.0).items_center().children(|ui| {
                    ui.icon(IconName::FileCode)
                        .size(12)
                        .text_color(colors.tertiary)
                        .passive();
                    ui.text(format!("{} 个文件", changes.files.len()))
                        .text_size(11.5)
                        .font_medium()
                        .text_color(colors.secondary)
                        .no_shrink();
                });
                for file in changes.files.iter().take(5) {
                    let short = Path::new(file)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(file);
                    ui.row()
                        .px(6.5)
                        .py(2.0)
                        .rounded(6.0)
                        .bg(tag_bg)
                        .children(|ui| {
                            ui.text(short)
                                .mono()
                                .text_size(11.5)
                                .text_color(colors.secondary)
                                .no_shrink();
                        });
                }
                if changes.files.len() > 5 {
                    ui.text(format!("+{}", changes.files.len() - 5))
                        .text_size(11.5)
                        .text_color(colors.tertiary)
                        .no_shrink();
                }
            });
        }
        if !changes.checks.is_empty() {
            ui.flow().w_fill().gap(6.0).children(|ui| {
                for check in &changes.checks {
                    render_check(ui, check);
                }
            });
        }
    });
}

fn render_check(ui: &mut Ui<'_>, check: &Check) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let (prefix, fg): (&str, Color) = match check.status {
        CheckStatus::Passed => ("✓", colors.diff_add),
        CheckStatus::Failed => ("✕", colors.error),
        CheckStatus::Unavailable => ("⏸", chrome::amber_accent(dark)),
    };
    ui.row()
        .px(7.5)
        .py(2.5)
        .gap(4.0)
        .items_center()
        .rounded(999.0)
        .bg(fg.alpha(if dark { 0.14 } else { 0.08 }))
        .children(|ui| {
            ui.text(prefix)
                .text_size(11.0)
                .font_semibold()
                .text_color(fg)
                .no_shrink();
            ui.text(&check.label)
                .text_size(11.5)
                .font_medium()
                .text_color(fg)
                .no_shrink();
        });
}
