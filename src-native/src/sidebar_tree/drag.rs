use cpui::{Key, Rect, Response, Ui};

use super::{TreeAction, feedback::Feedback};
use crate::{sessions::ProjectGroup, sidebar_state::SidebarState};

pub(crate) struct Move {
    cwd: Option<String>,
    from: String,
    to: String,
}

impl Move {
    pub(crate) fn apply(self, state: &mut SidebarState, groups: &[ProjectGroup]) -> bool {
        // Resolve paths against the latest scan, including items behind “展开显示”.
        let paths = if let Some(cwd) = &self.cwd {
            let Some(group) = groups.iter().find(|g| g.cwd == *cwd) else {
                return false;
            };
            state
                .order
                .sessions(group)
                .into_iter()
                .map(|s| s.path.clone())
                .collect()
        } else {
            state
                .order
                .projects(groups, &state.hidden_projects)
                .into_iter()
                .map(|i| groups[i].cwd.clone())
                .collect()
        };
        state
            .order
            .reorder(self.cwd.as_deref(), paths, &self.from, &self.to)
    }
}

struct Held {
    cwd: Option<String>,
    path: String,
    pinned: bool,
    start: (f32, f32),
    active: bool,
    cancelled: bool,
}

#[derive(Default)]
pub(crate) struct Drag {
    held: Option<Held>,
    pointer: Option<(f32, f32)>,
    seen: bool,
    target: Option<(String, Rect)>,
    feedback: Feedback,
}

impl Drag {
    pub(crate) fn opacity(&self, ui: &mut Ui<'_>, path: &str, folder: bool) -> f32 {
        let source = self.active()
            && self
                .held
                .as_ref()
                .is_some_and(|h| h.path == path && h.cwd.is_none() == folder);
        1.0 - 0.6 * ui.animate("drag-source", f32::from(source))
    }

    pub(crate) fn active(&self) -> bool {
        self.held.as_ref().is_some_and(|h| h.active && !h.cancelled)
    }

    pub(super) fn begin(&mut self, ui: &mut Ui<'_>) {
        self.target = None;
        self.seen = false;
        self.pointer = ui.input().pointer;
        if ui.input().pressed {
            self.held = None;
        }
        if let Some(held) = &mut self.held {
            held.cancelled |= ui.input().cancel || ui.take_key(Key::Escape);
            if let Some((x, y)) = self.pointer {
                held.active |= (x - held.start.0).hypot(y - held.start.1) >= 6.0;
            }
        }
    }

    pub(crate) fn press(
        &mut self,
        ui: &Ui<'_>,
        row: &Response,
        cwd: Option<&str>,
        path: &str,
        title: &str,
        pinned: bool,
    ) {
        if !row.pressed() || !ui.input().pressed || ui.input().touch {
            return;
        }
        let Some(start) = self.pointer else { return };
        self.held = Some(Held {
            cwd: cwd.map(str::to_owned),
            path: path.to_owned(),
            pinned,
            start,
            active: false,
            cancelled: false,
        });
        self.feedback = Feedback::new(title, row.rect(), start.1, cwd.is_none());
    }

    pub(crate) fn target(&mut self, cwd: Option<&str>, path: &str, pinned: bool, rect: Rect) {
        let (Some(h), Some((_, y))) = (&self.held, self.pointer) else {
            return;
        };
        if !h.active || h.cancelled || h.cwd.as_deref() != cwd || h.pinned != pinned {
            return;
        }
        if h.path == path {
            self.seen = true;
        } else if rect.h > 0.0 && y >= rect.y - 0.5 && y < rect.y + rect.h + 0.5 {
            // A folder target spans its whole expanded subtree. Move down after it, up before it.
            let edge = if self.seen { rect.y + rect.h } else { rect.y };
            self.target = Some((path.to_owned(), Rect::new(rect.x, edge, rect.w, 2.0)));
        }
    }

    pub(super) fn finish(
        &mut self,
        ui: &mut Ui<'_>,
        scroll: &Response,
        click: Option<TreeAction>,
    ) -> Option<TreeAction> {
        let viewport = ui.scroll_rect(scroll);
        let inside = self.pointer.is_some_and(|(x, y)| viewport.contains(x, y));
        if !inside || !self.seen {
            self.target = None;
        }
        let show = self.active() && ui.input().down;
        self.feedback
            .draw(ui, scroll, show, self.target.as_ref().map(|t| t.1));
        if ui.input().down {
            return click;
        }
        let Some(held) = self.held.take() else {
            return click;
        };
        if held.cancelled {
            return None;
        }
        if !held.active {
            return click;
        }
        // Releasing over the source after a drag must not also open or collapse it.
        if !ui.input().released {
            return None;
        }
        let (to, _) = self.target.take()?;
        Some(TreeAction::Move(Move {
            cwd: held.cwd,
            from: held.path,
            to,
        }))
    }
}
