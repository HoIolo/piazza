use super::{Action, Snapshot};
use crate::orchestration::{
    self as core, Host, artifact, chat, live_reply, local_test, origin::Origin,
};

pub(super) async fn execute(
    host: &Host,
    action: Action,
) -> Result<(Option<String>, Option<String>), String> {
    match action {
        Action::Refresh => Ok((None, None)),
        Action::Send(message) => {
            chat::super_agent_send(host.clone(), message).await?;
            Ok((None, None))
        }
        Action::Approve(run) => {
            core::orchestration_approve(host.clone(), run).await?;
            Ok((None, Some("已批准计划并入队执行".into())))
        }
        Action::ApproveTask(run, task) => {
            core::orchestration_approve_task(host.clone(), run, task).await?;
            Ok((None, Some(format!("已批准工单 #{task} 授权并入队执行"))))
        }
        Action::AnswerTask(run, task, answer) => {
            core::orchestration_answer_task(host.clone(), run, task, answer).await?;
            Ok((None, Some(format!("已回复工单 #{task} 并恢复执行"))))
        }
        Action::AcceptReview(run, task) => {
            core::orchestration_accept_review(host.clone(), run, task).await?;
            Ok((None, Some(format!("已确认验收工单 #{task}"))))
        }
        Action::ApplyPatch(run, task, attempt) => {
            let res = artifact::orchestration_apply_patch(host.clone(), run, task, attempt).await?;
            Ok((None, Some(res.summary)))
        }
        Action::CreateBranch(run, task, attempt) => {
            let res =
                artifact::orchestration_create_branch(host.clone(), run, task, attempt).await?;
            Ok((None, Some(res.summary)))
        }
        Action::Cancel(run, task) => {
            core::orchestration_cancel(host.clone(), run, task).await?;
            Ok((None, Some(format!("已取消工单 #{task}"))))
        }
        Action::Retry(run, task, attempt) => {
            core::orchestration_retry(host.clone(), run, task, attempt).await?;
            Ok((None, Some(format!("已重新排队执行工单 #{task}"))))
        }
        Action::Test(run, task, attempt) => {
            local_test::orchestration_approve_local_test(host.clone(), run, task, attempt).await?;
            Ok((None, Some("已授权执行本机测试".into())))
        }
        Action::Patch(run, task, attempt) => {
            let patch = artifact::orchestration_patch(host.clone(), run, task, attempt).await?;
            Ok((Some(patch), None))
        }
        Action::SetPolicy(policy) => {
            let label = policy.autonomy.label();
            core::orchestration_set_policy(host.clone(), policy).await?;
            Ok((None, Some(format!("授权档位已切换为「{label}」"))))
        }
        Action::UpsertSource(input) => {
            let saved = core::orchestration_upsert_source(host.clone(), input).await?;
            Ok((None, Some(format!("已保存事件源「{}」", saved.name))))
        }
        Action::DeleteSource(id) => {
            core::orchestration_delete_source(host.clone(), id).await?;
            Ok((None, Some("已移除事件源".into())))
        }
        Action::SaveProfile(workspace, input) => {
            let saved = core::orchestration_save_profile(host.clone(), workspace, input).await?;
            Ok((None, Some(format!("已保存角色 @{}（{}）", saved.id, saved.name))))
        }
        Action::DeleteProfile(workspace, scope, id) => {
            core::orchestration_delete_profile(host.clone(), workspace, scope, id.clone()).await?;
            Ok((None, Some(format!("已移除角色 @{id} 的自定义配置"))))
        }
    }
}

pub(super) async fn snapshot(
    host: Host,
    cwd: String,
    selected: String,
    patch: Option<String>,
    notice: Option<String>,
) -> Result<Snapshot, String> {
    let chats = chat::super_agent_chats(host.clone()).await?;
    let workspace = dunce::canonicalize(&cwd)
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or(cwd);
    let turns = if selected.is_empty() {
        Vec::new()
    } else {
        chat::super_agent_turns(host.clone(), selected.clone()).await?
    };
    let mut ids = if workspace.is_empty() {
        core::orchestration_list(host.clone(), None).await?
    } else {
        core::orchestration_list(host.clone(), Some(Origin::Workspace { path: workspace.clone() }))
            .await?
    };
    ids.extend(turns.iter().filter_map(|turn| turn.run_id));
    let attention = core::orchestration_attention(host.clone()).await?;
    ids.extend(attention.iter().map(|item| item.run_id));
    ids.sort_unstable();
    ids.dedup();
    let mut runs = Vec::new();
    for id in ids.into_iter().rev().take(30) {
        if let Ok(run) = core::orchestration_read(host.clone(), id).await {
            runs.push(run);
        }
    }
    let active = core::orchestration_active_tickets(host.clone()).await?;
    let policy = if workspace.is_empty() {
        None
    } else {
        core::orchestration_get_policy(host.clone(), workspace.clone())
            .await
            .ok()
    };
    let sources = core::orchestration_list_sources(
        host.clone(),
        (!workspace.is_empty()).then_some(workspace.clone()),
    )
    .await
    .unwrap_or_default();
    let profiles =
        core::orchestration_list_profiles((!workspace.is_empty()).then_some(workspace))
            .await
            .unwrap_or_default();
    let live = live_reply::super_agent_live_replies(&host, selected)?;
    Ok(Snapshot {
        chats,
        turns,
        runs,
        live,
        patch,
        attention,
        active,
        policy,
        sources,
        profiles,
        notice,
    })
}
