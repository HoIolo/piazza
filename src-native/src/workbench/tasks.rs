use super::{service::Action, task_actions};
use crate::{
    orchestration::model::{RunSnapshot, TaskSnapshot, TaskStatus},
    skin,
};
use cpui::{Color, IconName, Ui};

pub fn ui(
    run: &RunSnapshot,
    ui: &mut Ui<'_>,
    busy: bool,
    target: &mut Option<i64>,
) -> Option<Action> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut selected = None;
    ui.key(run.id, |ui| {
        ui.column()
            .w_fill()
            .rounded(layout.card)
            .border(1, colors.border)
            .bg(colors.surface)
            .shadow_sm()
            .p(layout.gutter)
            .gap(layout.medium)
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(layout.small)
                    .children(|ui| {
                        ui.icon(IconName::Layers)
                            .size(16)
                            .text_color(colors.agent_accent);
                        ui.heading(&run.goal).w_fill();
                        if run.tasks.iter().any(|t| t.status == TaskStatus::Draft)
                            && ui
                                .button("批准并执行计划")
                                .icon(IconName::Check)
                                .primary()
                                .small()
                                .disabled(busy)
                                .clicked()
                        {
                            selected = Some(Action::Approve(run.id));
                        }
                    });
                for task in &run.tasks {
                    ui.key(task.id, |ui| {
                        if let Some(a) = task_ui(run.id, task, ui, busy, target) {
                            selected = Some(a);
                        }
                    });
                }
            });
    });
    selected
}

fn task_ui(
    run: i64,
    task: &TaskSnapshot,
    ui: &mut Ui<'_>,
    busy: bool,
    target: &mut Option<i64>,
) -> Option<Action> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let (badge, fg) = status_style(&task.status, &colors);
    let mut action = None;
    ui.column()
        .w_fill()
        .p(layout.medium)
        .gap(layout.small)
        .rounded(layout.item_radius)
        .border(1, colors.hairline)
        .bg(colors.canvas)
        .children(|ui| {
            ui.row()
                .w_fill()
                .items_center()
                .gap(layout.small)
                .children(|ui| {
                    if task.status == TaskStatus::Running {
                        ui.spinner();
                    }
                    ui.text(&task.input.title).font_semibold().w_fill();
                    ui.row()
                        .px(8.0)
                        .py(2.0)
                        .rounded(999.0)
                        .bg(fg.alpha(0.12))
                        .children(|ui| {
                            ui.text(badge).text_size(11.5).text_color(fg).font_medium();
                        });
                });
            if task.status == TaskStatus::Draft {
                ui.text(&task.input.instruction).w_fill().text_sm().muted();
            }
            if let Some(report) = task.outcome.as_ref().and_then(|o| o.report()) {
                ui.text(&report.text).w_fill().text_sm().selectable();
            }
            action = task_actions::action_row(run, task, ui, busy, target);
        });
    action
}

fn status_style(status: &TaskStatus, colors: &skin::Palette) -> (&'static str, Color) {
    match status {
        TaskStatus::Draft => ("待批准", colors.orange_access),
        TaskStatus::Queued => ("排队中", colors.secondary),
        TaskStatus::Running => ("运行中", colors.blue),
        TaskStatus::Cancelling => ("取消中", colors.tertiary),
        TaskStatus::Succeeded => ("已完成", colors.diff_add),
        TaskStatus::Failed => ("失败", colors.error),
        TaskStatus::Cancelled => ("已取消", colors.tertiary),
        TaskStatus::Interrupted => ("已中断", colors.orange_access),
    }
}
