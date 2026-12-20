use serde::{Deserialize, Serialize};

use super::model::{Check, TaskAccess, TaskStatus};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AutonomyLevel {
    Manual,
    #[default]
    Balanced,
    TrustedLocal,
}

impl AutonomyLevel {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Balanced => "balanced",
            Self::TrustedLocal => "trustedLocal",
        }
    }

    pub(crate) fn parse(raw: &str) -> Self {
        match raw {
            "manual" => Self::Manual,
            "trustedLocal" => Self::TrustedLocal,
            _ => Self::Balanced,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Manual => "全手动审批",
            Self::Balanced => "平衡自治",
            Self::TrustedLocal => "信任本地验证",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspacePolicy {
    pub workspace: String,
    pub autonomy: AutonomyLevel,
    pub allow_shell_checks: bool,
}

impl WorkspacePolicy {
    pub(crate) fn default_for(workspace: String) -> Self {
        Self {
            workspace,
            autonomy: AutonomyLevel::Balanced,
            allow_shell_checks: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum MandateAccess {
    ReadOnly,
    IsolatedEdit,
}

impl MandateAccess {
    pub(crate) fn from_task_access(access: &TaskAccess) -> Self {
        match access {
            TaskAccess::ReadOnly => Self::ReadOnly,
            TaskAccess::WorkspaceCopy => Self::IsolatedEdit,
        }
    }

    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            Self::ReadOnly => "readOnly",
            Self::IsolatedEdit => "isolatedEdit",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Mandate {
    pub id: i64,
    pub granted_by: String,
    pub reason: String,
    pub access_mode: MandateAccess,
    #[serde(default)]
    pub allowed_paths: Vec<String>,
    pub allow_shell: bool,
    pub max_steps: u32,
    pub max_duration_secs: u64,
    pub max_revisions: u32,
    pub can_publish: bool,
    pub created_at: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MandateDraft {
    pub granted_by: String,
    pub reason: String,
    pub access_mode: MandateAccess,
    #[serde(default)]
    pub allowed_paths: Vec<String>,
    pub allow_shell: bool,
    pub max_steps: u32,
    pub max_duration_secs: u64,
    pub max_revisions: u32,
    pub can_publish: bool,
}

impl MandateDraft {
    pub(crate) fn for_task(
        policy: &WorkspacePolicy,
        access: &TaskAccess,
        granted_by: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        let access_mode = MandateAccess::from_task_access(access);
        let edit = matches!(access_mode, MandateAccess::IsolatedEdit);
        Self {
            granted_by: granted_by.into(),
            reason: reason.into(),
            access_mode,
            allowed_paths: Vec::new(),
            allow_shell: policy.allow_shell_checks,
            max_steps: if edit { 40 } else { 24 },
            max_duration_secs: 900,
            max_revisions: 2,
            can_publish: false,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaskProgress {
    pub phase: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub summary: String,
    #[serde(default)]
    pub step: u32,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HumanQuestion {
    pub question: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub context: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TicketEvent {
    pub id: i64,
    pub task_id: i64,
    pub attempt: i64,
    pub kind: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub created_at: i64,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AttentionKind {
    AwaitingAnswer,
    AwaitingApproval,
    WatchdogAlert,
    AwaitingReview,
    Blocked,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AttentionItem {
    pub kind: AttentionKind,
    pub run_id: i64,
    pub task_id: i64,
    pub attempt: i64,
    pub workspace: String,
    pub chat_id: Option<String>,
    pub title: String,
    pub goal: String,
    pub summary: String,
    pub status: TaskStatus,
    pub access: TaskAccess,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<HumanQuestion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mandate: Option<Mandate>,
    #[serde(default)]
    pub changed_files: Vec<String>,
    #[serde(default)]
    pub checks: Vec<Check>,
    pub can_apply_patch: bool,
    pub needs_local_test: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applied_ref: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SourceKind {
    DesktopChat,
    LocalGit,
    GithubPoll,
}

impl SourceKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::DesktopChat => "desktopChat",
            Self::LocalGit => "localGit",
            Self::GithubPoll => "githubPoll",
        }
    }

    pub(crate) fn parse(raw: &str) -> Self {
        match raw {
            "localGit" => Self::LocalGit,
            "githubPoll" => Self::GithubPoll,
            _ => Self::DesktopChat,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SourceConfig {
    #[serde(default = "default_interval")]
    pub interval_secs: u64,
    #[serde(default)]
    pub repo: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub allowed_authors: Vec<String>,
    #[serde(default)]
    pub watch_prompt: String,
}

fn default_interval() -> u64 {
    120
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SourceRecord {
    pub id: i64,
    pub kind: SourceKind,
    pub workspace: String,
    pub name: String,
    pub enabled: bool,
    pub config: SourceConfig,
    pub cursor: String,
    pub last_polled_at: Option<i64>,
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SourceInput {
    pub id: Option<i64>,
    pub kind: SourceKind,
    pub workspace: String,
    pub name: String,
    pub enabled: bool,
    pub config: SourceConfig,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ActiveTicketSummary {
    pub run_id: i64,
    pub task_id: i64,
    pub workspace: String,
    pub chat_id: Option<String>,
    pub title: String,
    pub status: TaskStatus,
    pub access: TaskAccess,
    pub step: u32,
    pub progress_summary: Option<String>,
    pub source_kind: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PatchApplyResult {
    pub mode: String,
    pub target: String,
    pub files: Vec<String>,
    pub summary: String,
}
