use std::collections::{HashMap, HashSet};

use cpui::Ui;

use crate::{
    sidebar_resize,
    sidebar_title::MarqueeState,
    sidebar_tree::{drag::Drag, order::Order},
    skin,
};

pub const PAGE_SIZE: usize = 5;

pub struct SidebarState {
    pub open: bool,
    pub projects_open: bool,
    pub width: f32,
    preferred: f32,
    dragging: bool,
    pub collapsed: HashSet<String>,
    pub hidden_projects: HashSet<String>,
    pub order: Order,
    pub drag: Drag,
    pub visible_counts: HashMap<String, usize>,
    pub hovered: Option<String>,
    pub next_hovered: Option<String>,
    pub open_menu: Option<String>,
    pub next_open_menu: Option<String>,
    pub confirm_delete: Option<String>,
    pub renaming_session: Option<(String, String, Option<String>)>,
    pub worktree_cwd: Option<String>,
    pub worktree_branch: String,
    pub worktree_error: Option<String>,
    pub marquee: MarqueeState,
}

impl Default for SidebarState {
    fn default() -> Self {
        let default_w = skin::layout().sidebar;
        Self {
            open: true,
            projects_open: true,
            width: default_w,
            preferred: default_w,
            dragging: false,
            collapsed: HashSet::new(),
            hidden_projects: HashSet::new(),
            order: Order::load(),
            drag: Drag::default(),
            visible_counts: HashMap::new(),
            hovered: None,
            next_hovered: None,
            open_menu: None,
            next_open_menu: None,
            confirm_delete: None,
            renaming_session: None,
            worktree_cwd: None,
            worktree_branch: String::new(),
            worktree_error: None,
            marquee: MarqueeState::default(),
        }
    }
}

impl SidebarState {
    pub fn preferred(&self) -> f32 {
        self.preferred
    }

    pub fn begin_frame(&mut self) {
        self.next_hovered = None;
        self.next_open_menu = None;
    }

    pub fn end_frame(&mut self) {
        self.hovered = self.next_hovered.take();
        self.open_menu = self.next_open_menu.take();
        self.marquee.tick(self.hovered.as_deref());
        if self.open_menu.is_none() {
            self.confirm_delete = None;
            self.worktree_cwd = None;
            self.worktree_error = None;
        }
    }

    pub fn is_active_row(&self, key: &str) -> bool {
        !self.drag.active()
            && (self.hovered.as_deref() == Some(key) || self.open_menu.as_deref() == Some(key))
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn visible_limit(&self, cwd: &str) -> usize {
        self.visible_counts.get(cwd).copied().unwrap_or(PAGE_SIZE)
    }

    pub fn toggle_more(&mut self, cwd: &str, total: usize) {
        let current = self.visible_limit(cwd);
        let next = if current < total {
            current + PAGE_SIZE
        } else {
            PAGE_SIZE
        };
        self.visible_counts.insert(cwd.to_owned(), next);
    }

    pub fn update_width(&mut self, ui: &mut Ui<'_>, panel_open: bool) {
        let mut max = sidebar_resize::max_width(ui.window_size().0);
        if panel_open {
            let reserve = crate::workspace::PANEL_MIN_WIDTH + crate::workspace::CHAT_MIN_WIDTH;
            max = max.min((ui.window_size().0 - reserve).max(sidebar_resize::MIN_WIDTH));
        }
        if self.dragging {
            if let Some((x, _)) = ui.input().pointer {
                self.preferred = x.round().clamp(sidebar_resize::MIN_WIDTH, max);
            }
            if ui.input().cancel || !ui.input().down {
                self.dragging = false;
            }
        }
        let clamped = self.preferred.clamp(sidebar_resize::MIN_WIDTH, max);
        let target = if self.open { 1.0 } else { 0.0 };
        let t = if self.dragging {
            target
        } else {
            ui.animate_slower("sidebar-open", target, 280.0 / 180.0)
        };
        self.width = clamped * t;
    }

    pub fn resize_handle(&mut self, ui: &mut Ui<'_>) {
        if !self.open {
            return;
        }
        sidebar_resize::render(ui, &mut self.preferred, &mut self.dragging);
    }

    pub fn toggle_project(&mut self, cwd: &str) {
        if !self.collapsed.remove(cwd) {
            self.collapsed.insert(cwd.to_owned());
        }
        self.visible_counts.remove(cwd);
    }

    pub fn toggle_pin_project(&mut self, cwd: &str) {
        if !self.order.pinned_projects.remove(cwd) {
            self.order.pinned_projects.insert(cwd.to_owned());
        }
    }

    pub fn toggle_pin_session(&mut self, path: &str) {
        self.order.invalidate_sessions();
        if !self.order.pinned_sessions.remove(path) {
            self.order.pinned_sessions.insert(path.to_owned());
        }
    }
}
