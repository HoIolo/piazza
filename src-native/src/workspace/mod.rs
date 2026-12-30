#[cfg(any(windows, target_os = "macos"))]
mod browser;
#[cfg(any(windows, target_os = "macos"))]
mod browser_address;
#[cfg(any(windows, target_os = "macos"))]
mod browser_host;
mod file_dialogs;
pub(crate) mod file_icons;
mod file_menu;
mod file_pane;
mod file_view;
mod media_preview;
mod panel_header;
mod panel_launcher;
pub mod panel_resize_style;
mod panel_sessions;
#[cfg(test)]
mod panel_state_tests;
mod panel_tab_button;
mod panel_tabs;
mod panel_view;
mod panel_width;
mod panel_width_pref;
mod review_pane;
mod side_chat;
mod source_view;
mod terminal_keys;
mod terminal_pane;
mod terminal_screen;
mod terminal_workspace;

use cpui::Ui;

use panel_tabs::{Kind, Tab};
pub use panel_width::{CHAT_MIN as CHAT_MIN_WIDTH, MIN_WIDTH as PANEL_MIN_WIDTH};
pub use terminal_pane::Terminal;
pub use terminal_workspace::basename_or;

#[derive(Default)]
pub struct Panel {
    pub open: bool,
    pub width: f32,
    tabs: Vec<Tab>,
    selected: Option<u64>,
    next_id: u64,
    closing: Option<u64>,
    sizing: panel_width::Width,
    sessions: panel_sessions::SessionPanels,
}

impl Panel {
    pub fn new() -> Self {
        Self {
            sizing: panel_width::Width::load(),
            ..Self::default()
        }
    }

    pub fn open_review(&mut self) {
        self.open_review_file(None);
    }

    pub fn open_review_file(&mut self, path: Option<String>) {
        self.open = true;
        let tab = self.select_or_open(Kind::Review);
        tab.open_review(path);
    }

    pub fn open_files(&mut self) {
        self.open = true;
        self.select_or_open(Kind::Files);
    }

    pub fn open_file_preview(&mut self, path: String) {
        self.open = true;
        if file_pane::is_html(&path) {
            self.select_or_open(Kind::Browser).navigate(path);
        } else {
            self.select_or_open(Kind::Files).open_file(path);
        }
    }

    pub fn open_swarm(&mut self) {
        self.open = true;
        self.select_or_open(Kind::Swarm);
    }

    pub fn close_swarm(&mut self) {
        let ids: Vec<u64> = self
            .tabs
            .iter()
            .filter(|t| t.kind == Kind::Swarm)
            .map(|t| t.id)
            .collect();
        for id in ids {
            self.remove(id);
        }
    }

    pub fn hide_browsers(&mut self) {
        panel_tabs::hide_all(&mut self.tabs);
    }

    pub fn switch_session(
        &mut self,
        from_cwd: &str,
        from_session: Option<&str>,
        to_cwd: &str,
        to_session: Option<&str>,
    ) {
        panel_tabs::hide_all(&mut self.tabs);
        self.closing = None;
        let outgoing = panel_sessions::SessionSnapshot {
            open: self.open,
            tabs: std::mem::take(&mut self.tabs),
            selected: self.selected.take(),
        };
        if let Some(prev) = from_session.filter(|s| !s.is_empty())
            && !from_cwd.is_empty()
        {
            self.sessions.save(from_cwd, prev, outgoing);
        } else {
            let mut discarded = outgoing.tabs;
            panel_tabs::stop_all_media(&mut discarded);
        }
        let next = to_session
            .filter(|s| !s.is_empty())
            .and_then(|s| self.sessions.take(to_cwd, s))
            .unwrap_or_default();
        self.open = next.open;
        self.tabs = next.tabs;
        self.selected = next.selected;
    }

    pub fn discard_current(&mut self) {
        panel_tabs::stop_all_media(&mut self.tabs);
        self.open = false;
        self.tabs.clear();
        self.selected = None;
        self.closing = None;
    }

    pub fn forget_session(&mut self, path: &str) {
        self.sessions.forget(path);
    }

    pub fn poll_all(&mut self) {
        for tab in &mut self.tabs {
            tab.poll();
        }
        self.sessions.poll_all();
    }

    pub fn cancel_all_busy(&mut self) {
        for tab in &mut self.tabs {
            tab.cancel_busy();
        }
        self.sessions.cancel_all_busy();
    }

    pub fn has_pending_work(&self) -> bool {
        self.tabs.iter().any(Tab::has_pending_work) || self.sessions.has_pending_work()
    }

    pub fn active_status(&self) -> crate::chat_pool::BgStatus {
        panel_sessions::status_of(&self.tabs)
    }

    pub fn parked_status_for(&self, cwd: &str, path: &str) -> crate::chat_pool::BgStatus {
        self.sessions.status_for(cwd, path)
    }

    pub fn project_running(&self, active_cwd: &str, cwd: &str) -> bool {
        (crate::chat::same_path(active_cwd, cwd) && self.active_status().running)
            || self.sessions.project_running(cwd)
    }

    pub fn update_width(&mut self, ui: &mut Ui<'_>, sidebar: f32, allowed: bool) {
        let video_active = self.open
            && allowed
            && self
                .tabs
                .iter()
                .any(|tab| self.selected == Some(tab.id) && tab.is_video_preview());
        self.sizing.set_media_expanded(video_active);
        self.width = self.sizing.update(ui, self.open && allowed, sidebar);
        if !self.open || !allowed {
            panel_tabs::hide_all(&mut self.tabs);
        }
    }

    fn select_or_open(&mut self, kind: Kind) -> &mut Tab {
        if let Some(index) = self.tabs.iter().position(|tab| tab.kind == kind) {
            self.selected = Some(self.tabs[index].id);
            &mut self.tabs[index]
        } else {
            self.open_tab(kind)
        }
    }

    fn open_tab(&mut self, kind: Kind) -> &mut Tab {
        self.next_id += 1;
        let index = panel_tabs::next_index(&self.tabs, kind);
        self.tabs.push(Tab::new(self.next_id, index, kind));
        self.selected = Some(self.next_id);
        self.tabs.last_mut().expect("new workspace tab")
    }

    fn remove(&mut self, id: u64) {
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
            self.tabs[index].stop_media();
            self.tabs.remove(index);
            if self.tabs.is_empty() {
                (self.open, self.selected) = (false, None);
            } else if self.selected == Some(id) {
                self.selected = self
                    .tabs
                    .get(index)
                    .or_else(|| self.tabs.last())
                    .map(|tab| tab.id);
            }
        }
    }
}
