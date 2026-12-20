use cpui::{CursorIcon, IconName, Rect, Sizing, Ui};

use super::{Workbench, WorkbenchTab, attention_card, chrome, portraits, service::Action};
use crate::{orchestration::model::TaskStatus, skin};

pub const HUD_WIDTH: f32 = 296.0;

pub fn rail(
    state: &mut Workbench,
    ui: &mut Ui<'_>,
    busy: bool,
) -> (Option<Action>, Option<WorkbenchTab>) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let mut action = None;
    let mut open_tab = None;

    let active_workers: Vec<_> = state
        .snapshot
        .active
        .iter()
        .filter(|t| {
            matches!(
                t.status,
                TaskStatus::Running | TaskStatus::Verifying | TaskStatus::Queued
            )
        })
        .cloned()
        .collect();
    let running_count = active_workers
        .iter()
        .filter(|t| matches!(t.status, TaskStatus::Running | TaskStatus::Verifying))
        .count();
    let attention_count = state.snapshot.attention.len();
    let surface_bg = if dark {
        colors.agent_panel
    } else {
        colors.surface
    };

    ui.row().w(HUD_WIDTH).h_fill().gap(0.0).children(|ui| {
        ui.canvas(1.0, Sizing::FILL).passive().paint(move |p| {
            p.rect(
                Rect::new(0.0, 0.0, 1.0, p.size().1),
                colors.border,
            );
        });
        ui.column()
            .w(HUD_WIDTH - 1.0)
            .h_fill()
            .bg(colors.agent_sidebar)
            .p(12.0)
            .gap(10.0)
            .children(|ui| {
                // Clean minimal drawer header with close button
                ui.row().w_fill().px(2.0).items_center().gap(6.0).children(|ui| {
                    ui.text("任务抽屉")
                        .text_size(13.0)
                        .font_semibold()
                        .text_color(colors.primary);
                    if attention_count > 0 {
                        chrome::attention_badge(ui, attention_count);
                    }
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
                    let (_, close) = ui
                        .row()
                        .w(24.0)
                        .h(24.0)
                        .center()
                        .rounded(6.0)
                        .hover(|s| s.bg(colors.hover))
                        .children_with_response(|ui| {
                            ui.icon(IconName::Close)
                                .size(13)
                                .text_color(colors.secondary)
                                .passive();
                        });
                    if close.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if close.clicked() {
                        state.show_hud = false;
                    }
                });

                // Scrollable Pending Decisions + Active Tasks
                ui.scroll().fill().pr(4.0).gap(10.0).children(|ui| {
                    ui.row().w_fill().px(2.0).items_center().children(|ui| {
                        ui.text("待处理")
                            .text_size(11.5)
                            .font_medium()
                            .text_color(colors.tertiary);
                        ui.spacer();
                        if attention_count > 0 {
                            ui.text(format!("{attention_count} 项"))
                                .text_size(11.0)
                                .text_color(chrome::amber_accent(dark));
                        }
                    });

                    if state.snapshot.attention.is_empty() {
                        ui.row()
                            .w_fill()
                            .px(10.0)
                            .py(9.0)
                            .rounded(10.0)
                            .bg(surface_bg.alpha(0.75))
                            .children(|ui| {
                                ui.text("暂无需要你确认的事项")
                                    .text_size(12.0)
                                    .text_color(colors.tertiary)
                                    .w_fill();
                            });
                    } else {
                        let items = state.snapshot.attention.clone();
                        for item in items.iter().take(5) {
                            let (card_action, open_detail) = attention_card::render(
                                item,
                                &mut state.answer_drafts,
                                ui,
                                busy,
                                true,
                            );
                            if let Some(a) = card_action {
                                action = Some(a);
                            }
                            if open_detail {
                                state.selected_attention = Some(item.task_id);
                                open_tab = Some(WorkbenchTab::Attention);
                            }
                        }
                        if items.len() > 5 {
                            let (_, more) = ui
                                .row()
                                .w_fill()
                                .py(6.0)
                                .center()
                                .rounded(8.0)
                                .bg(colors.hover)
                                .children_with_response(|ui| {
                                    ui.text(format!("查看其余 {} 项 →", items.len() - 5))
                                        .text_size(11.5)
                                        .font_medium()
                                        .text_color(colors.agent_accent);
                                });
                            if more.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if more.clicked() {
                                open_tab = Some(WorkbenchTab::Attention);
                            }
                        }
                    }

                    ui.row().w_fill().px(2.0).pt(4.0).items_center().children(|ui| {
                        ui.text("后台运行中")
                            .text_size(11.5)
                            .font_medium()
                            .text_color(colors.tertiary);
                        ui.spacer();
                        if running_count > 0 {
                            ui.text(format!("{running_count} 并行"))
                                .text_size(11.0)
                                .text_color(colors.agent_accent);
                        }
                    });

                    if active_workers.is_empty() {
                        ui.row()
                            .w_fill()
                            .px(10.0)
                            .py(9.0)
                            .rounded(10.0)
                            .bg(surface_bg.alpha(0.75))
                            .children(|ui| {
                                ui.text("当前无运行中任务")
                                    .text_size(12.0)
                                    .text_color(colors.tertiary)
                                    .w_fill();
                            });
                    } else {
                        for worker in &active_workers {
                            let targeted = state.target == Some(worker.task_id);
                            let task_agent = state
                                .snapshot
                                .runs
                                .iter()
                                .flat_map(|r| r.tasks.iter())
                                .find(|t| t.id == worker.task_id)
                                .map(|t| (t.input.agent_id.as_deref(), t.input.access.clone()));
                            let matched_profile = task_agent
                                .as_ref()
                                .and_then(|(aid, _)| *aid)
                                .and_then(|aid| state.snapshot.profiles.iter().find(|p| p.id == aid));
                            let task_access = task_agent
                                .as_ref()
                                .map(|(_, a)| a.clone())
                                .unwrap_or(crate::orchestration::model::TaskAccess::ReadOnly);
                            let (_, row) = ui
                                .row()
                                .w_fill()
                                .p(9.0)
                                .gap(8.0)
                                .items_center()
                                .rounded(10.0)
                                .bg(if targeted {
                                    colors.agent_tint
                                } else {
                                    surface_bg
                                })
                                .border(
                                    1,
                                    if targeted {
                                        colors.agent_accent.alpha(0.40)
                                    } else {
                                        colors.border
                                    },
                                )
                                .hover(|s| s.bg(colors.hover))
                                .children_with_response(|ui| {
                                    portraits::circle_for_profile(
                                        ui,
                                        matched_profile,
                                        task_agent.as_ref().and_then(|(aid, _)| *aid),
                                        &task_access,
                                        24.0,
                                    );
                                    ui.column().fill().min_w(0.0).gap(2.0).children(|ui| {
                                        ui.row().w_fill().items_center().gap(6.0).children(|ui| {
                                            ui.text(&worker.title)
                                                .text_size(12.0)
                                                .font_medium()
                                                .text_color(colors.primary)
                                                .truncate()
                                                .w_fill();
                                            if matches!(
                                                worker.status,
                                                TaskStatus::Running | TaskStatus::Verifying
                                            ) {
                                                ui.spinner().size(10.5);
                                            }
                                        });
                                        let step_line = match &worker.progress_summary {
                                            Some(sum) if worker.step > 0 => {
                                                format!("第 {} 步 · {sum}", worker.step)
                                            }
                                            Some(sum) => sum.clone(),
                                            None => chrome::status_style(&worker.status, &colors)
                                                .0
                                                .into(),
                                        };
                                        ui.text(step_line)
                                            .text_size(11.0)
                                            .text_color(colors.secondary)
                                            .truncate()
                                            .w_fill();
                                    });
                                });
                            if row.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if row.clicked() {
                                state.target = if targeted { None } else { Some(worker.task_id) };
                            }
                        }
                    }
                });

                // Single quiet footer link
                let (_, link) = ui
                    .row()
                    .w_fill()
                    .h(30.0)
                    .px(10.0)
                    .gap(5.0)
                    .center()
                    .rounded(8.0)
                    .bg(surface_bg)
                    .border(1, colors.border)
                    .hover(|s| s.bg(colors.hover))
                    .children_with_response(|ui| {
                        ui.text(if attention_count > 0 {
                            "打开待处理收件箱 →"
                        } else {
                            "查看全部后台记录 →"
                        })
                        .text_size(12.0)
                        .text_color(colors.secondary);
                    });
                if link.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if link.clicked() {
                    open_tab = Some(if attention_count > 0 {
                        WorkbenchTab::Attention
                    } else {
                        WorkbenchTab::AllRuns
                    });
                }
            });
    });

    (action, open_tab)
}
