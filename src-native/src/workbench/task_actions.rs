use super::service::Action;
use crate::orchestration::model::{CheckStatus, TaskSnapshot, TaskStatus};
use cpui::{IconName, Ui};

pub(super) fn action_row(
    run: i64,
    task: &TaskSnapshot,
    ui: &mut Ui<'_>,
    busy: bool,
    target: &mut Option<i64>,
) -> Option<Action> {
    let report = task.outcome.as_ref().and_then(|o| o.report());
    let changes = report.and_then(|r| r.changes.as_ref());
    let mut action = None;
    ui.row()
        .w_fill()
        .gap(crate::skin::layout().tiny)
        .children(|ui| {
            if matches!(task.status, TaskStatus::Queued | TaskStatus::Running)
                && ui
                    .button("取消任务")
                    .small()
                    .ghost()
                    .disabled(busy)
                    .clicked()
            {
                action = Some(Action::Cancel(run, task.id));
            }
            if matches!(
                task.status,
                TaskStatus::Failed | TaskStatus::Cancelled | TaskStatus::Interrupted
            ) && ui
                .button("重试")
                .icon(IconName::Refresh)
                .small()
                .outline()
                .disabled(busy)
                .clicked()
            {
                action = Some(Action::Retry(run, task.id, task.attempt));
            }
            if let Some(changes) = changes {
                if !changes.files.is_empty()
                    && ui
                        .button("审阅补丁")
                        .icon(IconName::FileCode)
                        .small()
                        .outline()
                        .disabled(busy)
                        .clicked()
                {
                    action = Some(Action::Patch(run, task.id, task.attempt));
                }
                if changes.checks.iter().any(|c| {
                    c.status == CheckStatus::Unavailable && c.label == "项目测试 · npm test"
                }) && ui
                    .button("允许本地测试")
                    .small()
                    .outline()
                    .disabled(busy)
                    .clicked()
                {
                    action = Some(Action::Test(run, task.id, task.attempt));
                }
            }
            if !matches!(task.status, TaskStatus::Draft)
                && ui.button("跟进").small().ghost().clicked()
            {
                *target = Some(task.id);
            }
        });
    action
}
