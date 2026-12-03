use super::{Action, Snapshot};
use crate::orchestration::{
    self as core, Host, artifact, chat, live_reply, local_test, origin::Origin,
};

pub(super) async fn execute(host: &Host, action: Action) -> Result<Option<String>, String> {
    match action {
        Action::Refresh => {}
        Action::Send(message) => chat::super_agent_send(host.clone(), message).await?,
        Action::Approve(run) => {
            core::orchestration_approve(host.clone(), run).await?;
        }
        Action::Cancel(run, task) => {
            core::orchestration_cancel(host.clone(), run, task).await?;
        }
        Action::Retry(run, task, attempt) => {
            core::orchestration_retry(host.clone(), run, task, attempt).await?;
        }
        Action::Test(run, task, attempt) => {
            local_test::orchestration_approve_local_test(host.clone(), run, task, attempt).await?;
        }
        Action::Patch(run, task, attempt) => {
            return artifact::orchestration_patch(host.clone(), run, task, attempt)
                .await
                .map(Some);
        }
    }
    Ok(None)
}

pub(super) async fn snapshot(
    host: Host,
    cwd: String,
    selected: String,
    patch: Option<String>,
) -> Result<Snapshot, String> {
    let chats = chat::super_agent_chats(host.clone()).await?;
    let workspace = dunce::canonicalize(&cwd)
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or(cwd);
    let chats = chats
        .into_iter()
        .filter(|chat| chat.workspace == workspace)
        .collect();
    let turns = if selected.is_empty() {
        Vec::new()
    } else {
        chat::super_agent_turns(host.clone(), selected.clone()).await?
    };
    let mut ids = if workspace.is_empty() {
        Vec::new()
    } else {
        core::orchestration_list(host.clone(), Some(Origin::Workspace { path: workspace })).await?
    };
    ids.extend(turns.iter().filter_map(|turn| turn.run_id));
    ids.sort_unstable();
    ids.dedup();
    let mut runs = Vec::new();
    for id in ids.into_iter().rev().take(25) {
        runs.push(core::orchestration_read(host.clone(), id).await?);
    }
    let live = live_reply::super_agent_live_replies(&host, selected)?;
    Ok(Snapshot {
        chats,
        turns,
        runs,
        live,
        patch,
    })
}
