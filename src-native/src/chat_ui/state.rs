use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[path = "live_turn.rs"]
pub(super) mod live_turn;

pub use super::live_steer::PendingSteer;
pub use super::questionnaire_parse::{QuestionDraft, QuestionnaireState};
use super::{
    stream_reveal::StreamReveal,
    types::{Message, MessageSegment, ToolExec},
};

#[derive(Default)]
pub struct UiState {
    pub live_tools: std::sync::Arc<HashMap<String, ToolExec>>,
    pub history_revision: u64,
    pub timeline_revision: u64,
    pub live_order: Vec<String>,
    pub live_rounds: Vec<Message>,
    pub compaction_errors: HashMap<u64, String>,
    pub live_segments: Vec<MessageSegment>,
    pub pending_steers: Vec<PendingSteer>,
    pub pending_follow_ups: Vec<(String, String)>,
    pub follow_up_queue: Vec<String>,
    pub prompt_confirmed: bool,
    pub steer_seq: u64,
    pub live_thinking_active: bool,
    pub compacting: bool,
    pub paused: bool,
    pub turn_started_at: Option<Instant>,
    pub turn_started_ms: Option<u64>,
    pub last_turn_duration_ms: Option<u64>,
    pub live_speed: super::token_metrics::LiveSpeed,
    pub round_timings: HashMap<u64, super::token_metrics::RoundTiming>,
    pub expanded_exchanges: HashSet<usize>,
    pub expanded_groups: HashSet<String>,
    pub expanded_errors: HashSet<String>,
    pub expanded_images: HashSet<String>,
    pub expanded_tools: HashSet<String>,
    pub expanded_files: HashSet<usize>,
    pub editing_user: Option<usize>,
    pub edit_draft: String,
    pub edit_raw: String,
    pub pending_edit_prompt: Option<String>,
    pub pending_fork_user: Option<usize>,
    pub copied_key: Option<(String, Instant)>,
    pub wrapped_code: HashSet<u64>,
    pub rail_hover: Option<usize>,
    pub rail_preview: Option<usize>,
    pub rail_preview_rect: Option<cpui::Rect>,
    pub history: crate::timeline_window::HistoryWindow,
    pub questionnaire: QuestionnaireState,
    pub hovered: HashSet<String>,
    pub next_hovered: HashSet<String>,
    pub stream_reveal: StreamReveal,
    pub send_flight: super::send_flight::SendFlight,
    pub cwd: String,
    pub pending_open_file: Option<String>,
    pub turn_file_changes: Vec<(u64, Vec<super::file_change_collect::FileChange>)>,
}

impl UiState {
    pub fn begin_frame(&mut self) {
        self.expire_copied();
        self.stream_reveal.begin_frame();
        self.hovered = std::mem::take(&mut self.next_hovered);
    }

    pub fn is_hovered(&self, key: &str) -> bool {
        self.hovered.contains(key)
    }

    pub fn track_hover(&mut self, ui: &cpui::Ui<'_>, rect: cpui::Rect, key: String) {
        if pointer_in(ui, rect) {
            self.next_hovered.insert(key);
        }
    }

    pub fn expire_copied(&mut self) {
        if self
            .copied_key
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() > Duration::from_millis(1600))
        {
            self.copied_key = None;
        }
    }

    pub fn is_copied(&self, key: &str) -> bool {
        self.copied_key
            .as_ref()
            .is_some_and(|(k, at)| k == key && at.elapsed() <= Duration::from_millis(1600))
    }

    pub fn mark_copied(&mut self, key: impl Into<String>) {
        self.copied_key = Some((key.into(), Instant::now()));
    }

    pub fn next_steer_seq(&mut self) -> u64 {
        self.steer_seq += 1;
        self.steer_seq
    }

    pub fn elapsed_ms(&self) -> Option<u64> {
        self.turn_started_at.map(|t| t.elapsed().as_millis() as u64)
    }

    pub fn record_turn_file_changes(
        &mut self,
        turn_key: u64,
        changes: Vec<super::file_change_collect::FileChange>,
    ) {
        if changes.is_empty() {
            return;
        }
        if let Some((_, existing)) = self
            .turn_file_changes
            .iter_mut()
            .find(|(k, _)| k.abs_diff(turn_key) <= 10_000)
        {
            *existing =
                super::file_change_collect::merge_file_changes(std::mem::take(existing), &changes);
        } else {
            self.turn_file_changes.push((turn_key, changes));
            if self.turn_file_changes.len() > 64 {
                self.turn_file_changes.remove(0);
            }
        }
        self.history_revision = self.history_revision.wrapping_add(1);
    }

    pub fn turn_changes_for(
        &self,
        user_timestamp: Option<u64>,
    ) -> &[super::file_change_collect::FileChange] {
        let Some(ts) = user_timestamp else {
            return &[];
        };
        self.turn_file_changes
            .iter()
            .filter(|(k, _)| k.abs_diff(ts) <= 10_000)
            .min_by_key(|(k, _)| k.abs_diff(ts))
            .map_or(&[], |(_, list)| list.as_slice())
    }
}

pub fn pointer_in(ui: &cpui::Ui<'_>, r: cpui::Rect) -> bool {
    r.w > 0.0
        && r.h > 0.0
        && ui
            .input()
            .pointer
            .is_some_and(|(x, y)| x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h)
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}
