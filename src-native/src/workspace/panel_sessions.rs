use std::collections::VecDeque;

use super::panel_tabs::{self, Tab};
use crate::{chat::same_path, chat_pool::BgStatus};

/// Maximum number of idle parked sessions whose right-side panel state is retained in memory.
/// Sessions with running/pending side chats are never evicted.
const MAX_IDLE_SESSIONS: usize = 12;

#[derive(Default)]
pub(super) struct SessionSnapshot {
    pub open: bool,
    pub tabs: Vec<Tab>,
    pub selected: Option<u64>,
}

impl SessionSnapshot {
    pub fn is_empty(&self) -> bool {
        !self.open && self.tabs.is_empty()
    }

    pub fn has_pending_work(&self) -> bool {
        self.tabs.iter().any(Tab::has_pending_work)
    }

    pub fn status(&self) -> BgStatus {
        status_of(&self.tabs)
    }
}

struct ParkedSession {
    cwd: String,
    session: String,
    snapshot: SessionSnapshot,
}

#[derive(Default)]
pub(super) struct SessionPanels {
    entries: VecDeque<ParkedSession>,
}

impl SessionPanels {
    pub fn save(&mut self, cwd: &str, session: &str, mut snapshot: SessionSnapshot) {
        panel_tabs::hide_all(&mut snapshot.tabs);
        self.remove_matching(cwd, session);
        if snapshot.is_empty() {
            return;
        }
        self.entries.push_front(ParkedSession {
            cwd: cwd.to_owned(),
            session: session.to_owned(),
            snapshot,
        });
        self.evict_excess_idle();
    }

    pub fn take(&mut self, cwd: &str, session: &str) -> Option<SessionSnapshot> {
        let idx = self
            .entries
            .iter()
            .position(|e| same_path(&e.cwd, cwd) && same_path(&e.session, session))?;
        Some(self.entries.remove(idx)?.snapshot)
    }

    pub fn forget(&mut self, path: &str) {
        let mut i = 0;
        while i < self.entries.len() {
            if same_path(&self.entries[i].session, path) {
                if let Some(mut entry) = self.entries.remove(i) {
                    panel_tabs::stop_all_media(&mut entry.snapshot.tabs);
                }
            } else {
                i += 1;
            }
        }
    }

    pub fn poll_all(&mut self) {
        for entry in &mut self.entries {
            for tab in &mut entry.snapshot.tabs {
                tab.poll();
            }
        }
    }

    pub fn cancel_all_busy(&mut self) {
        for entry in &mut self.entries {
            for tab in &mut entry.snapshot.tabs {
                tab.cancel_busy();
            }
        }
    }

    pub fn has_pending_work(&self) -> bool {
        self.entries.iter().any(|e| e.snapshot.has_pending_work())
    }

    pub fn status_for(&self, cwd: &str, path: &str) -> BgStatus {
        self.entries
            .iter()
            .find(|e| same_path(&e.cwd, cwd) && same_path(&e.session, path))
            .map(|e| e.snapshot.status())
            .unwrap_or_default()
    }

    pub fn project_running(&self, cwd: &str) -> bool {
        self.entries
            .iter()
            .any(|e| same_path(&e.cwd, cwd) && e.snapshot.status().running)
    }

    fn remove_matching(&mut self, cwd: &str, session: &str) {
        if let Some(idx) = self
            .entries
            .iter()
            .position(|e| same_path(&e.cwd, cwd) && same_path(&e.session, session))
            && let Some(mut old) = self.entries.remove(idx)
        {
            panel_tabs::stop_all_media(&mut old.snapshot.tabs);
        }
    }

    fn evict_excess_idle(&mut self) {
        let mut idle = self
            .entries
            .iter()
            .filter(|e| !e.snapshot.has_pending_work())
            .count();
        while idle > MAX_IDLE_SESSIONS {
            let Some(idx) = self
                .entries
                .iter()
                .rposition(|e| !e.snapshot.has_pending_work())
            else {
                break;
            };
            if let Some(mut evicted) = self.entries.remove(idx) {
                panel_tabs::stop_all_media(&mut evicted.snapshot.tabs);
            }
            idle -= 1;
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

pub(super) fn status_of(tabs: &[Tab]) -> BgStatus {
    BgStatus {
        running: tabs.iter().any(Tab::is_busy),
        waiting_input: tabs.iter().any(Tab::is_waiting_input),
    }
}
