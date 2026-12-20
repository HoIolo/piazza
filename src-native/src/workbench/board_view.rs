use cpui::{CursorIcon, IconName, Rect, Sizing, Ui};

use super::{
    Workbench, WorkbenchTab, agents_view, attention_card, chrome, service::Action, sources_view,
    tasks,
};
use crate::{
    chat::Chat,
    markdown,
    orchestration::model::{RunSnapshot, TaskSnapshot, TaskStatus},
    sessions::ProjectGroup,
    skin, timeline_blocks,
};

pub fn workbench_board(
    state: &mut Workbench,
    ui: &mut Ui<'_>,
    _cwd: &mut String,
    _projects: &[ProjectGroup],
    chat: &mut Chat,
    avail: f32,
) -> Option<Action> {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let busy = state.is_user_busy();
    let mut action = None;

    ui.column()
        .fill()
        .bg(colors.agent_canvas)
        .gap(0.0)
        .children(|ui| {
            // Only show clean 2-tab bar inside 「后台与监听」 (「待处理」 is its own clean dedicated screen!)
            if state.tab != WorkbenchTab::Attention {
                ui.row()
                    .w_fill()
                    .px(layout.large)
                    .py(10.0)
                    .gap(6.0)
                    .items_center()
                    .bg(colors.agent_sidebar)
                    .children(|ui| {
                        let tabs = [
                            (
                                WorkbenchTab::AllRuns,
                                "工单记录",
                                state.snapshot.runs.len(),
                            ),
                            (
                                WorkbenchTab::Agents,
                                "Agent 角色",
                                state
                                    .snapshot
                                    .profiles
                                    .iter()
                                    .filter(|p| p.enabled)
                                    .count(),
                            ),
                            (
                                WorkbenchTab::Sources,
                                "权限与监听",
                                state
                                    .snapshot
                                    .sources
                                    .iter()
                                    .filter(|s| s.enabled)
                                    .count(),
                            ),
                        ];
                        for (tab, label, count) in tabs {
                            let active = state.tab == tab;
                            let (_, pill) = ui
                                .row()
                                .h(28.0)
                                .px(11.0)
                                .gap(6.0)
                                .items_center()
                                .rounded(8.0)
                                .bg(if active {
                                    colors.agent_tint
                                } else {
                                    colors.surface.alpha(0.0)
                                })
                                .hover(|s| s.bg(colors.hover))
                                .children_with_response(|ui| {
                                    ui.text(label)
                                        .text_size(12.5)
                                        .when(active, |t| t.font_semibold())
                                        .text_color(if active {
                                            colors.agent_accent
                                        } else {
                                            colors.secondary
                                        });
                                    if count > 0 {
                                        ui.text(count.to_string())
                                            .text_size(11.0)
                                            .text_color(colors.tertiary);
                                    }
                                });
                            if pill.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if pill.clicked() {
                                state.tab = tab;
                            }
                        }

                        ui.spacer();

                        let running = state.running_count();
                        if running > 0 {
                            ui.row()
                                .px(9.0)
                                .py(3.5)
                                .gap(6.0)
                                .items_center()
                                .rounded(999.0)
                                .bg(colors.agent_tint)
                                .children(|ui| {
                                    ui.spinner().size(10.5);
                                    ui.text(format!("{running} 个任务并行中"))
                                        .text_size(11.5)
                                        .font_medium()
                                        .text_color(colors.agent_accent);
                                });
                        }
                        if ui
                            .button("刷新")
                            .icon(IconName::Refresh)
                            .icon_only()
                            .small()
                            .ghost()
                            .disabled(busy)
                            .clicked()
                        {
                            action = Some(Action::Refresh);
                        }
                    });

                ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
                    p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), colors.border);
                });
            }

            // Feedback Banners
            if state.notice.is_some() || state.error.is_some() {
                ui.column()
                    .w_fill()
                    .px(layout.large)
                    .pt(10.0)
                    .gap(6.0)
                    .children(|ui| {
                        if let Some(note) = &state.notice {
                            chrome::notice_banner(ui, note);
                        }
                        if let Some(error) = &state.error {
                            timeline_blocks::error_banner(ui, error);
                        }
                    });
            }

            // Tab Body
            match state.tab {
                WorkbenchTab::Attention => {
                    if let Some(a) = attention_console(state, ui, busy, avail) {
                        action = Some(a);
                    }
                }
                WorkbenchTab::AllRuns => {
                    if let Some(a) = runs_console(state, ui, busy, avail) {
                        action = Some(a);
                    }
                }
                WorkbenchTab::Agents => {
                    if let Some(a) = agents_view::render(state, ui, chat, busy, avail) {
                        action = Some(a);
                    }
                }
                WorkbenchTab::Sources => {
                    let body_w = (avail - 2.0).max(320.0);
                    ui.column()
                        .w(body_w)
                        .h_fill()
                        .px(layout.large)
                        .pt(layout.gutter)
                        .children(|ui| {
                            if let Some(a) = sources_view::render(state, ui, busy) {
                                action = Some(a);
                            }
                        });
                }
            }
        });

    action
}

fn attention_console(
    state: &mut Workbench,
    ui: &mut Ui<'_>,
    busy: bool,
    avail: f32,
) -> Option<Action> {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let mut action = None;

    if state.snapshot.attention.is_empty() {
        ui.column().fill().center().gap(10.0).children(|ui| {
            ui.row()
                .w(44.0)
                .h(44.0)
                .center()
                .rounded(12.0)
                .bg(colors.diff_add.alpha(if dark { 0.16 } else { 0.10 }))
                .children(|ui| {
                    ui.icon(IconName::Check)
                        .size(20)
                        .text_color(colors.diff_add)
                        .passive();
                });
            ui.text("待处理已清空")
                .text_size(16.0)
                .font_semibold()
                .text_color(colors.primary);
            ui.text("当前没有需要确认的问题、暂停异常或待应用补丁。")
                .text_size(13.0)
                .text_color(colors.secondary);
        });
        return None;
    }

    if state.selected_attention.is_none()
        || !state
            .snapshot
            .attention
            .iter()
            .any(|i| Some(i.task_id) == state.selected_attention)
    {
        state.selected_attention = state.snapshot.attention.first().map(|i| i.task_id);
    }

    let items = state.snapshot.attention.clone();
    let selected_id = state.selected_attention;
    let mut next_selected = selected_id;
    let stage_w = (avail - 2.0).max(480.0);
    let left_w = if stage_w >= 860.0 { 276.0 } else { 224.0 };
    let right_w = (stage_w - left_w - 1.0).max(260.0);
    let right_px = if right_w >= 620.0 {
        layout.large
    } else {
        layout.gutter
    };

    ui.row().w(stage_w).h_fill().gap(0.0).children(|ui| {
        // Left Priority Inbox Queue
        ui.column()
            .w(left_w)
            .h_fill()
            .p(12.0)
            .gap(8.0)
            .bg(colors.agent_sidebar)
            .children(|ui| {
                ui.row().w_fill().px(2.0).items_center().children(|ui| {
                    ui.text(format!("需你处理（{}）", items.len()))
                        .text_size(12.0)
                        .font_medium()
                        .text_color(colors.secondary);
                    ui.spacer();
                    if ui
                        .button("刷新")
                        .icon(IconName::Refresh)
                        .icon_only()
                        .small()
                        .ghost()
                        .disabled(busy)
                        .clicked()
                    {
                        action = Some(Action::Refresh);
                    }
                });
                ui.scroll().fill().pr(4.0).gap(6.0).children(|ui| {
                    for item in &items {
                        let active = selected_id == Some(item.task_id);
                        let (badge, accent) = chrome::attention_style(item.kind, dark, &colors);
                        let bg = if active {
                            colors.agent_tint
                        } else if dark {
                            colors.agent_panel
                        } else {
                            colors.surface
                        };
                        let (_, row) = ui
                            .column()
                            .w_fill()
                            .p(10.0)
                            .gap(5.0)
                            .rounded(10.0)
                            .bg(bg)
                            .border(
                                1,
                                if active {
                                    colors.agent_accent.alpha(0.36)
                                } else {
                                    colors.border
                                },
                            )
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                ui.row().w_fill().items_center().gap(6.0).children(|ui| {
                                    chrome::status_dot(ui, accent, false);
                                    ui.text(badge)
                                        .text_size(11.0)
                                        .font_medium()
                                        .text_color(accent)
                                        .no_shrink();
                                    ui.spacer();
                                    ui.text(format!("#{}", item.task_id))
                                        .text_size(11.0)
                                        .text_color(colors.tertiary)
                                        .no_shrink();
                                });
                                ui.text(&item.title)
                                    .text_size(13.0)
                                    .font_medium()
                                    .text_color(colors.primary)
                                    .truncate()
                                    .w_fill();
                                ui.text(&item.summary)
                                    .text_size(11.5)
                                    .text_color(colors.secondary)
                                    .truncate()
                                    .w_fill();
                            });
                        if row.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if row.clicked() {
                            next_selected = Some(item.task_id);
                        }
                    }
                });
            });

        ui.canvas(1.0, Sizing::FILL).passive().paint(move |p| {
            p.rect(Rect::new(0.0, 0.0, 1.0, p.size().1), colors.border);
        });

        // Right Ticket Detail Pane (explicit fixed width prevents wide tables from overflowing)
        ui.column()
            .w(right_w)
            .h_fill()
            .px(right_px)
            .pt(layout.gutter)
            .pb(layout.gutter)
            .gap(12.0)
            .children(|ui| {
                if let Some(item) = items.iter().find(|i| Some(i.task_id) == next_selected) {
                    let task_snapshot = find_task(&state.snapshot.runs, item.run_id, item.task_id);
                    ui.scroll().fill().pr(4.0).gap(12.0).children(|ui| {
                        let (card_action, _) = attention_card::render(
                            item,
                            &mut state.answer_drafts,
                            ui,
                            busy,
                            false,
                        );
                        if let Some(a) = card_action {
                            action = Some(a);
                        }

                        if let Some(task) = task_snapshot {
                            if let Some(report) = task.outcome.as_ref().and_then(|o| o.report()) {
                                ui.column()
                                    .w_fill()
                                    .p(15.0)
                                    .gap(8.0)
                                    .rounded(12.0)
                                    .bg(if dark {
                                        colors.agent_panel
                                    } else {
                                        colors.surface
                                    })
                                    .border(1, colors.border)
                                    .children(|ui| {
                                        ui.text("产出与校验报告")
                                            .text_size(13.0)
                                            .font_semibold()
                                            .text_color(colors.primary);
                                        if !report.text.trim().is_empty() {
                                            markdown::ui(ui, &report.text);
                                        }
                                        if let Some(changes) = &report.changes {
                                            tasks::render_changes(ui, changes);
                                        }
                                    });
                            }

                            if !task.events.is_empty() {
                                ui.column()
                                    .w_fill()
                                    .p(15.0)
                                    .gap(7.0)
                                    .rounded(12.0)
                                    .bg(if dark {
                                        colors.agent_panel
                                    } else {
                                        colors.surface
                                    })
                                    .border(1, colors.border)
                                    .children(|ui| {
                                        ui.text("执行记录")
                                            .text_size(13.0)
                                            .font_semibold()
                                            .text_color(colors.primary);
                                        for ev in &task.events {
                                            ui.row().w_fill().gap(8.0).items_start().children(
                                                |ui| {
                                                    chrome::tactical_tag(
                                                        ui,
                                                        event_label(&ev.kind),
                                                        colors.secondary,
                                                        colors.agent_canvas,
                                                    );
                                                    ui.text(&ev.summary)
                                                        .text_size(12.0)
                                                        .text_color(colors.secondary)
                                                        .w_fill();
                                                },
                                            );
                                        }
                                    });
                            }
                        }
                    });
                }
            });
    });

    state.selected_attention = next_selected;
    action
}

fn runs_console(
    state: &mut Workbench,
    ui: &mut Ui<'_>,
    busy: bool,
    avail: f32,
) -> Option<Action> {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let mut action = None;

    if state.selected_run.is_none() {
        state.selected_run = state.snapshot.runs.first().map(|r| r.id);
    }

    let stage_w = (avail - 2.0).max(480.0);
    let left_w = if stage_w >= 860.0 { 256.0 } else { 212.0 };
    let right_w = (stage_w - left_w - 1.0).max(260.0);
    let right_px = if right_w >= 620.0 {
        layout.large
    } else {
        layout.gutter
    };

    ui.row().w(stage_w).h_fill().gap(0.0).children(|ui| {
        ui.column()
            .w(left_w)
            .h_fill()
            .p(12.0)
            .gap(8.0)
            .bg(colors.agent_sidebar)
            .children(|ui| {
                ui.scroll().fill().pr(4.0).gap(6.0).children(|ui| {
                    if state.snapshot.runs.is_empty() {
                        ui.column()
                            .w_fill()
                            .p(12.0)
                            .gap(6.0)
                            .rounded(10.0)
                            .bg(if dark {
                                colors.agent_panel
                            } else {
                                colors.surface
                            })
                            .children(|ui| {
                                ui.text("暂无工单记录")
                                    .text_size(13.0)
                                    .font_medium()
                                    .text_color(colors.primary);
                                ui.text("在主对话中交办任务后，所有并行工单记录会汇总在这里。")
                                    .text_size(12.0)
                                    .text_color(colors.secondary)
                                    .w_fill();
                            });
                    }
                    for run in &state.snapshot.runs {
                        let active = state.selected_run == Some(run.id);
                        let total = run.tasks.len();
                        let done = run
                            .tasks
                            .iter()
                            .filter(|t| t.status == TaskStatus::Succeeded)
                            .count();
                        let running = run
                            .tasks
                            .iter()
                            .any(|t| matches!(t.status, TaskStatus::Running | TaskStatus::Verifying));
                        let attention = run.tasks.iter().any(|t| t.status.needs_attention());
                        let (badge, dot_col) = if attention {
                            ("待处理", chrome::amber_accent(dark))
                        } else if running {
                            ("并行中", colors.agent_accent)
                        } else if total > 0 && done == total {
                            ("已完成", colors.diff_add)
                        } else {
                            ("已结束", colors.tertiary)
                        };
                        let bg = if active {
                            colors.agent_tint
                        } else if dark {
                            colors.agent_panel
                        } else {
                            colors.surface
                        };
                        let (_, row) = ui
                            .column()
                            .w_fill()
                            .p(10.0)
                            .gap(6.0)
                            .rounded(10.0)
                            .bg(bg)
                            .border(
                                1,
                                if active {
                                    colors.agent_accent.alpha(0.36)
                                } else {
                                    colors.border
                                },
                            )
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                ui.row().w_fill().items_center().gap(6.0).children(|ui| {
                                    ui.text(format!("#{}", run.id))
                                        .text_size(11.0)
                                        .font_medium()
                                        .text_color(colors.tertiary);
                                    ui.spacer();
                                    if running {
                                        ui.spinner().size(10.0);
                                    } else {
                                        chrome::status_dot(ui, dot_col, false);
                                    }
                                    ui.text(badge).text_size(11.0).text_color(dot_col);
                                });
                                ui.text(&run.goal)
                                    .text_size(13.0)
                                    .font_medium()
                                    .text_color(colors.primary)
                                    .truncate()
                                    .w_fill();
                                ui.text(format!("{done}/{total} 已完成"))
                                    .text_size(11.0)
                                    .text_color(colors.tertiary);
                            });
                        if row.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if row.clicked() {
                            state.selected_run = Some(run.id);
                        }
                    }
                });
            });

        ui.canvas(1.0, Sizing::FILL).passive().paint(move |p| {
            p.rect(Rect::new(0.0, 0.0, 1.0, p.size().1), colors.border);
        });

        // Clean Full-Height Run Detail (NO duplicate composer at the bottom!)
        ui.column()
            .w(right_w)
            .h_fill()
            .px(right_px)
            .pt(layout.gutter)
            .pb(layout.gutter)
            .children(|ui| {
                let runs_ptr = state
                    .snapshot
                    .runs
                    .iter()
                    .position(|r| Some(r.id) == state.selected_run);
                if let Some(idx) = runs_ptr {
                    let run = &state.snapshot.runs[idx];
                    ui.scroll().fill().pr(4.0).pb(8.0).gap(layout.gutter).children(|ui| {
                        let mut task_state = tasks::TaskViewState {
                            drafts: &mut state.answer_drafts,
                            expanded: &mut state.expanded_tasks,
                            collapsed: &mut state.collapsed_tasks,
                            target: &mut state.target,
                            default_expanded: true,
                        };
                        if let Some(a) =
                            tasks::ui(run, &state.snapshot.profiles, &mut task_state, ui, busy)
                        {
                            action = Some(a);
                        }
                    });
                } else {
                    ui.column().fill().center().gap(8.0).children(|ui| {
                        ui.text("选择左侧工单查看完整记录")
                            .text_size(14.0)
                            .font_medium()
                            .text_color(colors.secondary);
                        ui.text("发起新任务请回到左侧「新对话」")
                            .text_size(12.5)
                            .text_color(colors.tertiary);
                    });
                }
            });
    });

    action
}

fn find_task(runs: &[RunSnapshot], run_id: i64, task_id: i64) -> Option<&TaskSnapshot> {
    runs.iter()
        .find(|r| r.id == run_id)
        .and_then(|r| r.tasks.iter().find(|t| t.id == task_id))
}

fn event_label(kind: &str) -> &'static str {
    match kind {
        "mandate" => "权限",
        "progress" => "进度",
        "tool_error" => "报错",
        "question" => "提问",
        "answer" => "回复",
        "watchdog_nudge" => "自动纠偏",
        "watchdog_pause" => "异常暂停",
        "watchdog_ok" => "巡检通过",
        "verify" => "校验",
        "applied" => "已落地",
        "trigger" => "外部触发",
        _ => "记录",
    }
}
