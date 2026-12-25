use serde::{Deserialize, Serialize};

use super::domain::{HumanQuestion, Mandate, TaskProgress, TicketEvent};
use super::origin::{workspace_path, Origin};

pub(crate) const VALID_THINKING_LEVELS: [&str; 7] =
    ["off", "minimal", "low", "medium", "high", "xhigh", "max"];

pub(crate) fn normalize_thinking_level(raw: &str) -> Option<String> {
    let key = raw.trim().to_ascii_lowercase();
    VALID_THINKING_LEVELS
        .iter()
        .find(|&&v| v == key)
        .map(|&v| v.to_owned())
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelRef {
    pub provider: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_level: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TaskAccess {
    ReadOnly,
    WorkspaceCopy,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaskInput {
    pub title: String,
    pub instruction: String,
    pub access: TaskAccess,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_level: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Draft {
    pub(super) request_id: String,
    pub(super) origin: Origin,
    pub(super) workspace: String,
    pub(super) goal: String,
    pub(super) model: ModelRef,
    pub(super) tasks: Vec<TaskInput>,
}

impl Draft {
    pub(super) fn validated(mut self) -> Result<Self, String> {
        bounded("请求 ID", &self.request_id, 128)?;
        self.origin = self.origin.validated()?;
        bounded("目标", &self.goal, 240)?;
        bounded("模型服务商", &self.model.provider, 128)?;
        bounded("模型 ID", &self.model.id, 256)?;
        self.model.thinking_level = self
            .model
            .thinking_level
            .as_deref()
            .and_then(normalize_thinking_level);
        if !(1..=8).contains(&self.tasks.len()) {
            return Err("计划需包含 1 至 8 个任务".into());
        }
        for task in &mut self.tasks {
            bounded("任务标题", &task.title, 120)?;
            bounded("任务指令", &task.instruction, 8000)?;
            if let Some(agent) = &task.agent_id {
                super::profiles::validate_slug(agent)?;
            }
            task.thinking_level = task
                .thinking_level
                .as_deref()
                .and_then(normalize_thinking_level);
        }
        self.workspace = workspace_path(&self.workspace)?;
        if matches!(&self.origin, Origin::Workspace { path } if path != &self.workspace) {
            return Err("计划来源与工作目录不一致".into());
        }
        Ok(self)
    }
}

pub(super) fn bounded(label: &str, value: &str, limit: usize) -> Result<(), String> {
    if value.trim().is_empty() || value.chars().take(limit + 1).count() > limit {
        return Err(format!("{label}长度须为 1 至 {limit} 字"));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TaskStatus {
    Draft,
    AwaitingApproval,
    Queued,
    Running,
    Cancelling,
    AwaitingAnswer,
    WatchdogPaused,
    Verifying,
    AwaitingReview,
    Succeeded,
    Failed,
    Cancelled,
    Interrupted,
}

impl TaskStatus {
    #[allow(dead_code)]
    pub(crate) fn needs_attention(self) -> bool {
        matches!(
            self,
            Self::Draft
                | Self::AwaitingApproval
                | Self::AwaitingAnswer
                | Self::WatchdogPaused
                | Self::AwaitingReview
                | Self::Failed
                | Self::Interrupted
        )
    }

    #[allow(dead_code)]
    pub(crate) fn is_active(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Running | Self::Cancelling | Self::Verifying
        )
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Report {
    pub text: String,
    pub session_path: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub input_cursor: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<Changes>,
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Changes {
    pub files: Vec<String>,
    pub checks: Vec<Check>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Check {
    pub label: String,
    pub status: CheckStatus,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution: Option<TestExecution>,
}

pub(super) const PROJECT_TEST: &str = "项目测试 · npm test";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TestExecution {
    Local,
    Container,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CheckStatus {
    Passed,
    Failed,
    Unavailable,
}

#[derive(Serialize)]
pub(super) struct TaskInputMessage {
    pub id: i64,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum Outcome {
    Succeeded {
        report: Report,
    },
    AwaitingReview {
        report: Report,
    },
    NeedsReview {
        report: Report,
    },
    AwaitingAnswer {
        question: HumanQuestion,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        report: Option<Report>,
    },
    WatchdogPaused {
        reason: String,
        #[serde(default)]
        suggestion: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        report: Option<Report>,
    },
    Failed {
        error: String,
    },
    Cancelled,
    Interrupted,
}

impl Outcome {
    pub(super) fn status(&self) -> &'static str {
        match self {
            Self::Succeeded { .. } => "succeeded",
            Self::AwaitingReview { .. } => "awaitingReview",
            Self::NeedsReview { .. } => "failed",
            Self::AwaitingAnswer { .. } => "awaitingAnswer",
            Self::WatchdogPaused { .. } => "watchdogPaused",
            Self::Failed { .. } => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }

    pub(crate) fn report(&self) -> Option<&Report> {
        match self {
            Self::Succeeded { report }
            | Self::AwaitingReview { report }
            | Self::NeedsReview { report } => Some(report),
            Self::AwaitingAnswer { report, .. } | Self::WatchdogPaused { report, .. } => {
                report.as_ref()
            }
            _ => None,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaskSnapshot {
    pub id: i64,
    pub input: TaskInput,
    pub status: TaskStatus,
    pub attempt: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub outcome: Option<Outcome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mandate: Option<Mandate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<TaskProgress>,
    #[serde(default)]
    pub source_kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<String>,
    #[serde(default)]
    pub watchdog_nudges: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applied_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<TicketEvent>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RunSnapshot {
    pub(crate) id: i64,
    pub(crate) revision: i64,
    pub(crate) origin: Origin,
    pub(crate) workspace: String,
    pub(crate) goal: String,
    pub(crate) model: ModelRef,
    pub(crate) tasks: Vec<TaskSnapshot>,
}

#[derive(Debug)]
pub(super) struct Claim {
    pub task_id: i64,
    pub attempt: i64,
    pub run_id: i64,
    pub workspace: String,
    pub goal: String,
    pub model: ModelRef,
    pub input: TaskInput,
    pub input_cursor: i64,
    pub local_test: Option<Report>,
    pub mandate: Option<Mandate>,
}
