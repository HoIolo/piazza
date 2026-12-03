use super::{Workbench, composer, service::Action, tasks};
use crate::{protocol::Model, skin, timeline_blocks};
use cpui::{CursorIcon, IconName, Rect, Sizing, Ui};

pub fn workbench_board(
    state: &mut Workbench,
    ui: &mut Ui<'_>,
    model: Option<&Model>,
) -> Option<Action> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let busy = state.incoming.is_some();
    let mut action = None;
    if state.selected_run.is_none() {
        state.selected_run = state.snapshot.runs.first().map(|r| r.id);
    }
    ui.row().fill().children(|ui| {
        ui.column()
            .w(248.0)
            .h_fill()
            .p(layout.medium)
            .gap(layout.small)
            .bg(colors.sidebar)
            .children(|ui| {
                ui.row().w_fill().items_center().children(|ui| {
                    ui.text("编排任务").font_semibold().w_fill();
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
                ui.scroll().fill().gap(4.0).children(|ui| {
                    if state.snapshot.runs.is_empty() {
                        ui.text("暂无编排计划").text_sm().muted();
                    }
                    for run in &state.snapshot.runs {
                        let active = state.selected_run == Some(run.id);
                        let (_, row) = ui
                            .column()
                            .w_fill()
                            .p(layout.small)
                            .gap(2.0)
                            .rounded(layout.item_radius)
                            .when(active, |c| c.bg(colors.selected))
                            .hover(|s| {
                                s.bg(if active {
                                    colors.selected
                                } else {
                                    colors.sidebar_hover
                                })
                            })
                            .children_with_response(|ui| {
                                ui.text(&run.goal).font_medium().truncate().w_fill();
                                ui.text(format!("{} 个子任务", run.tasks.len()))
                                    .text_size(11.5)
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
        ui.canvas(1.0, Sizing::FILL).paint(|p| {
            p.rect(Rect::new(0.0, 0.0, 1.0, p.size().1), colors.hairline);
        });
        ui.column()
            .fill()
            .p(layout.large)
            .gap(layout.gutter)
            .children(|ui| {
                if let Some(run) = state
                    .snapshot
                    .runs
                    .iter()
                    .find(|r| Some(r.id) == state.selected_run)
                {
                    ui.scroll().fill().gap(layout.gutter).children(|ui| {
                        if let Some(a) = tasks::ui(run, ui, busy, &mut state.target) {
                            action = Some(a);
                        }
                    });
                } else {
                    ui.column().fill().center().gap(8.0).children(|ui| {
                        ui.icon(IconName::Layers)
                            .size(28)
                            .text_color(colors.tertiary);
                        ui.heading("任务工作台");
                        ui.text("在下方输入目标创建新计划，或从左侧选择已有任务查看进度。")
                            .text_sm()
                            .muted();
                    });
                }
                if let Some(error) = &state.error {
                    timeline_blocks::error_banner(ui, error);
                }
                if let Some(a) = composer::composer_box(
                    state,
                    ui,
                    model,
                    busy,
                    "输入新任务目标，由工作台生成执行计划…",
                ) {
                    action = Some(a);
                }
            });
    });
    action
}
