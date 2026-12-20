use super::{attention_card::action_chip, chrome, service::Action};
use crate::{
    orchestration::model::{CheckStatus, TaskAccess, TaskSnapshot, TaskStatus},
    skin,
};
use cpui::{IconName, Ui};

pub(super) fn action_row(
    run: i64,
    task: &TaskSnapshot,
    ui: &mut Ui<'_>,
    busy: bool,
    target: &mut Option<i64>,
) -> Option<Action> {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let amber = chrome::amber_accent(dark);
    let report = task.outcome.as_ref().and_then(|o| o.report());
    let changes = report.and_then(|r| r.changes.as_ref());

    let needs_approval = matches!(task.status, TaskStatus::Draft | TaskStatus::AwaitingApproval);
    let can_cancel = matches!(
        task.status,
        TaskStatus::Draft
            | TaskStatus::AwaitingApproval
            | TaskStatus::Queued
            | TaskStatus::Running
            | TaskStatus::Verifying
            | TaskStatus::AwaitingAnswer
            | TaskStatus::WatchdogPaused
    );
    let can_retry = matches!(
        task.status,
        TaskStatus::Failed
            | TaskStatus::Cancelled
            | TaskStatus::Interrupted
            | TaskStatus::WatchdogPaused
    );
    let has_patch = changes.is_some_and(|c| !c.files.is_empty());
    let can_land_patch = has_patch
        && matches!(task.input.access, TaskAccess::WorkspaceCopy)
        && task.applied_ref.is_none();
    let can_accept = task.status == TaskStatus::AwaitingReview;
    let needs_local_test = changes.is_some_and(|c| {
        c.checks
            .iter()
            .any(|chk| chk.status == CheckStatus::Unavailable && chk.label == "项目测试 · npm test")
    });
    let can_followup = !matches!(task.status, TaskStatus::Draft | TaskStatus::AwaitingApproval);

    if !needs_approval
        && !can_cancel
        && !can_retry
        && !has_patch
        && !needs_local_test
        && !can_followup
    {
        return None;
    }

    let mut action = None;
    ui.flow()
        .w_fill()
        .pt(4.0)
        .gap(6.0)
        .items_center()
        .children(|ui| {
            if needs_approval
                && action_chip(
                    ui,
                    Some(IconName::Check),
                    "批准此工单",
                    colors.diff_add,
                    colors.diff_add.alpha(if dark { 0.18 } else { 0.11 }),
                    true,
                    busy,
                )
            {
                action = Some(Action::ApproveTask(run, task.id));
            }
            if has_patch
                && action_chip(
                    ui,
                    Some(IconName::FileCode),
                    "审阅补丁",
                    colors.agent_accent,
                    colors.agent_tint,
                    true,
                    busy,
                )
            {
                action = Some(Action::Patch(run, task.id, task.attempt));
            }
            if can_land_patch
                && action_chip(
                    ui,
                    Some(IconName::Check),
                    "应用到工作区",
                    colors.diff_add,
                    colors.diff_add.alpha(if dark { 0.18 } else { 0.11 }),
                    true,
                    busy,
                )
            {
                action = Some(Action::ApplyPatch(run, task.id, task.attempt));
            }
            if can_land_patch
                && action_chip(
                    ui,
                    Some(IconName::ArrowUpRight),
                    "建分支提交",
                    colors.agent_scout,
                    colors.agent_scout_tint,
                    true,
                    busy,
                )
            {
                action = Some(Action::CreateBranch(run, task.id, task.attempt));
            }
            if can_accept
                && action_chip(
                    ui,
                    None,
                    "确认归档",
                    colors.secondary,
                    colors.agent_panel,
                    false,
                    busy,
                )
            {
                action = Some(Action::AcceptReview(run, task.id));
            }
            if needs_local_test
                && action_chip(
                    ui,
                    Some(IconName::Terminal),
                    "允许本地测试",
                    amber,
                    amber.alpha(if dark { 0.16 } else { 0.10 }),
                    true,
                    busy,
                )
            {
                action = Some(Action::Test(run, task.id, task.attempt));
            }
            if can_retry
                && action_chip(
                    ui,
                    Some(IconName::Refresh),
                    "重试",
                    colors.agent_scout,
                    colors.agent_scout_tint,
                    true,
                    busy,
                )
            {
                action = Some(Action::Retry(run, task.id, task.attempt));
            }
            if can_followup {
                let active = *target == Some(task.id);
                let label = if active { "已选跟进" } else { "跟进" };
                let fg = if active {
                    colors.agent_accent
                } else {
                    colors.secondary
                };
                let bg = if active {
                    colors.agent_tint
                } else {
                    colors.agent_panel
                };
                if action_chip(ui, Some(IconName::ArrowUpRight), label, fg, bg, active, false) {
                    *target = if active { None } else { Some(task.id) };
                }
            }
            if can_cancel
                && action_chip(
                    ui,
                    None,
                    if needs_approval { "拒绝" } else { "取消任务" },
                    colors.danger_text,
                    colors.danger_surface,
                    false,
                    busy,
                )
            {
                action = Some(Action::Cancel(run, task.id));
            }
        });
    action
}
