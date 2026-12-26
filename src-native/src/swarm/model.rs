use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwarmTab {
    #[default]
    Overview,
    Board,
    Hive,
    Landings,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwarmPhase {
    #[default]
    Running,
    Paused,
    Ended,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueenStatus {
    Thinking,
    #[default]
    Standby,
    Paused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberKind {
    #[default]
    General,
    Readonly,
    Verifier,
}

impl MemberKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::General => "实施",
            Self::Readonly => "调研",
            Self::Verifier => "核实",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberStatus {
    Working,
    Waiting,
    #[default]
    Idle,
    Queued,
    Blocked,
    Retired,
}

impl MemberStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Working => "工作中",
            Self::Waiting => "等待中",
            Self::Idle => "空闲",
            Self::Queued => "排队中",
            Self::Blocked => "受阻",
            Self::Retired => "已退役",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    #[default]
    Pending,
    InProgress,
    Done,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerifiedState {
    #[default]
    Unverified,
    Verified,
    Stale,
}

impl VerifiedState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unverified => "未核实",
            Self::Verified => "已核实",
            Self::Stale => "核实后又改了",
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct QueenState {
    pub status: QueenStatus,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SwarmStep {
    pub tool: String,
    pub summary: String,
    pub running: bool,
    pub is_error: bool,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SwarmMember {
    pub name: String,
    pub kind: MemberKind,
    pub title: String,
    pub model: String,
    pub color_index: usize,
    pub status: MemberStatus,
    pub status_detail: String,
    pub current_action: String,
    pub paths: Vec<String>,
    pub tokens: u64,
    pub step_count: u32,
    pub steps: Vec<SwarmStep>,
    pub unlanded_files: Vec<String>,
    pub verified: VerifiedState,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SwarmTask {
    pub id: u32,
    pub title: String,
    pub worker: Option<String>,
    pub status: TaskStatus,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BoardPost {
    pub seq: u32,
    pub from: String,
    pub to: Vec<String>,
    pub intent: String,
    pub text: String,
    pub ts: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LandingRecord {
    pub id: String,
    pub worker: String,
    pub kind: String,
    pub status: String,
    pub files: Vec<String>,
    pub verified: VerifiedState,
    pub ts: u64,
    pub note: String,
    pub can_undo: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SwarmView {
    pub id: String,
    pub phase: SwarmPhase,
    pub goal: String,
    pub workspace: String,
    pub started_at: u64,
    pub ended_at: Option<u64>,
    pub summary: String,
    pub queen: QueenState,
    pub members: Vec<SwarmMember>,
    pub tasks: Vec<SwarmTask>,
    pub board: Vec<BoardPost>,
    pub landings: Vec<LandingRecord>,
}

impl SwarmView {
    pub fn done_tasks(&self) -> usize {
        self.tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Done)
            .count()
    }

    pub fn active_tasks(&self) -> usize {
        self.tasks
            .iter()
            .filter(|t| t.status != TaskStatus::Cancelled)
            .count()
    }

    pub fn total_tokens(&self) -> u64 {
        self.members.iter().map(|m| m.tokens).sum()
    }

    pub fn unlanded_workers(&self) -> usize {
        self.members
            .iter()
            .filter(|m| !m.unlanded_files.is_empty())
            .count()
    }

    pub fn member(&self, name: &str) -> Option<&SwarmMember> {
        self.members.iter().find(|m| m.name == name)
    }
}

#[derive(Default)]
pub struct SwarmState {
    pub view: Option<SwarmView>,
    pub tab: SwarmTab,
    pub filter_worker: Option<String>,
    pub board_filter: Option<String>,
    pub selected_worker: Option<String>,
    pub auto_opened_id: Option<String>,
    pub collapsed_card_id: Option<String>,
    pub notice: Option<String>,
    pub pending_open_panel: bool,
}

impl SwarmState {
    pub fn update(&mut self, next: Option<SwarmView>) {
        if let Some(view) = &next {
            let should_auto_open = view.phase == SwarmPhase::Running
                && self.auto_opened_id.as_deref() != Some(view.id.as_str());
            if should_auto_open {
                self.auto_opened_id = Some(view.id.clone());
                self.pending_open_panel = true;
            }
            if self.selected_worker.is_none()
                && let Some(first) = view.members.first()
            {
                self.selected_worker = Some(first.name.clone());
            }
        } else {
            self.filter_worker = None;
            self.board_filter = None;
            self.selected_worker = None;
        }
        self.view = next;
    }

    pub fn clear(&mut self) {
        self.view = None;
        self.filter_worker = None;
        self.board_filter = None;
        self.selected_worker = None;
        self.collapsed_card_id = None;
        self.notice = None;
        self.pending_open_panel = false;
    }

    pub fn inspect_worker(&mut self, worker: String) {
        self.tab = SwarmTab::Hive;
        self.selected_worker = Some(worker);
    }

    /// Detects a leading `@worker` (or `@all`) prefix targeting an active worker in the
    /// current Swarm. Never matches `@path/to/file.rs` because exact worker names contain
    /// neither slashes nor dots.
    pub fn parse_direct_mention_prefix(&self, draft: &str) -> Option<(String, String)> {
        let view = self.view.as_ref()?;
        if view.phase == SwarmPhase::Ended {
            return None;
        }
        let trimmed = draft.trim_start();
        let rest = trimmed.strip_prefix('@')?;
        let end = rest
            .find(|c: char| c.is_whitespace())
            .unwrap_or(rest.len());
        let token = &rest[..end];
        if token.is_empty() {
            return None;
        }
        let lower = token.to_ascii_lowercase();
        let canonical = if lower == "all" {
            "all".to_owned()
        } else {
            view.members
                .iter()
                .find(|m| m.status != MemberStatus::Retired && m.name.eq_ignore_ascii_case(&lower))?
                .name
                .clone()
        };
        let body = rest[end..].trim().to_owned();
        Some((canonical, body))
    }

    pub fn strip_direct_mention_prefix(&self, draft: &str) -> String {
        let trimmed = draft.trim_start();
        if let Some(rest) = trimmed.strip_prefix('@') {
            let end = rest
                .find(|c: char| c.is_whitespace())
                .unwrap_or(rest.len());
            rest[end..].trim_start().to_owned()
        } else {
            draft.to_owned()
        }
    }

    pub fn take_open_panel(&mut self) -> bool {
        std::mem::take(&mut self.pending_open_panel)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwarmUiAction {
    OpenPanel,
    InspectWorker(String),
    PrefillMention(String),
    ToggleCardCollapse,
    Pause,
    Resume,
    End,
    DirectMessage { to: String, text: String },
    Land(String),
    UndoLanding(String),
    Discard(String),
    OpenFile(String),
    OpenReview(Option<String>),
}
