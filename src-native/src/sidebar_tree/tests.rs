use std::time::{Duration, Instant};

use cpui::{Context, CursorIcon, Key, Offscreen};

use crate::{skin, visual::Preview, visual_fixture::fixture};

struct Tree {
    app: Preview,
    ctx: Context,
    surface: Offscreen,
    now: Instant,
}

impl Tree {
    fn new() -> Self {
        let mut tree = Self {
            app: Preview(fixture(true)),
            ctx: Context::new(skin::theme(false)),
            surface: Offscreen::new(1200.0, 820.0, 1.0).unwrap(),
            now: Instant::now(),
        };
        for _ in 0..5 {
            tree.frame();
        }
        tree
    }

    fn frame(&mut self) -> CursorIcon {
        self.now += Duration::from_millis(30);
        self.ctx.input.time = Some(self.now);
        self.ctx.frame(&mut self.surface, &mut self.app).cursor
    }

    fn press(&mut self, x: f32, y: f32) {
        self.ctx.input.pointer = Some((x, y));
        self.frame();
        self.frame();
        self.ctx.input.pressed = true;
        self.ctx.input.down = true;
        self.frame();
    }

    fn move_to(&mut self, y: f32) -> CursorIcon {
        self.ctx.input.pointer = Some((120.0, y));
        self.frame()
    }

    fn release(&mut self) {
        self.ctx.input.down = false;
        self.ctx.input.released = true;
        self.frame();
    }

    fn drag(&mut self, from: f32, to: f32) {
        self.press(120.0, from);
        assert_eq!(self.move_to(to), CursorIcon::Grabbing);
        self.release();
    }

    fn capture(&self, name: &str) {
        if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
            let f = self.surface.snapshot();
            crate::visual::write_preview(
                &std::path::Path::new(&dir).join(name),
                f.width,
                f.height,
                &f.pixels,
            )
            .unwrap();
        }
    }

    fn sessions(&self) -> Vec<&str> {
        let app = &self.app.0;
        app.sidebar
            .order
            .sessions(&app.projects.groups[0])
            .into_iter()
            .map(|s| s.path.as_str())
            .collect()
    }

    fn projects(&self) -> Vec<usize> {
        let app = &self.app.0;
        app.sidebar
            .order
            .projects(&app.projects.groups, &app.sidebar.hidden_projects)
    }
}

#[test]
fn pointer_reorders_sessions_and_expanded_projects() {
    let mut tree = Tree::new();
    tree.drag(262.0, 324.0);
    assert_eq!(tree.sessions(), ["1", "2", "0", "3", "4", "5"]);
    tree.drag(324.0, 262.0);
    assert_eq!(tree.sessions(), ["0", "1", "2", "3", "4", "5"]);
    tree.press(120.0, 231.0);
    for _ in 0..8 {
        tree.move_to(490.0);
    }
    tree.capture("sidebar-folder-drag.ppm");
    tree.release();
    assert_eq!(tree.projects(), [1, 0]);
    assert!(tree.app.0.sidebar.collapsed.is_empty());
    assert_eq!(tree.app.0.cwd, "piazza");
}

#[test]
fn scrolls_long_list_while_dragging_past_original_viewport() {
    let mut tree = Tree::new();
    let app = &mut tree.app.0;
    app.projects.groups[0]
        .sessions
        .extend((6..40).map(|i| crate::sessions::SessionMeta {
            id: i.to_string(),
            path: i.to_string(),
            title: format!("测试会话 {i}"),
            timestamp: String::new(),
            modified_ms: 0,
            created_ms: 0,
        }));
    app.sidebar.visible_counts.insert("piazza".into(), 40);
    tree.press(120.0, 262.0);
    for _ in 0..22 {
        tree.move_to(764.0);
    }
    tree.move_to(740.0);
    tree.capture("sidebar-session-drag.ppm");
    tree.release();
    assert!(tree.sessions().iter().position(|&p| p == "0").unwrap() > 17);
}

#[test]
fn drag_cancel_threshold_and_click_remain_distinct() {
    let mut tree = Tree::new();
    tree.press(120.0, 231.0);
    tree.move_to(484.0);
    tree.ctx.input.keys.push(Key::Escape);
    tree.move_to(231.0);
    tree.release();
    assert!(tree.app.0.sidebar.collapsed.is_empty());
    assert_eq!(tree.projects(), [0, 1]);
    tree.drag(231.0, 239.0);
    assert!(tree.app.0.sidebar.collapsed.is_empty());
    tree.press(120.0, 231.0);
    tree.move_to(233.0);
    tree.release();
    assert!(tree.app.0.sidebar.collapsed.contains("piazza"));
}

#[test]
fn drag_respects_project_and_pin_boundaries_and_ignores_buttons() {
    let mut tree = Tree::new();
    tree.app.0.sidebar.toggle_pin_session("0");
    tree.drag(262.0, 324.0);
    tree.drag(293.0, 490.0);
    assert_eq!(tree.sessions(), ["0", "1", "2", "3", "4", "5"]);
    tree.press(251.0, 293.0);
    assert_ne!(tree.move_to(324.0), CursorIcon::Grabbing);
    tree.release();
    assert_eq!(tree.sessions(), ["0", "1", "2", "3", "4", "5"]);
}
