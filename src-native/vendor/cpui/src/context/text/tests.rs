use cpui_render::Rect;

use crate::app::App;
use crate::context::Context;
use crate::input::Key;
use crate::offscreen::Offscreen;
use crate::theme::Theme;
use crate::ui::Ui;

#[derive(Default)]
struct ConversationPage {
    p1: Rect,
    p2: Rect,
    flow_start: Rect,
    flow_end: Rect,
    code_l1_start: Rect,
    code_l2_end: Rect,
    table_r1c1: Rect,
    table_r2c2: Rect,
    side_p: Rect,
}

impl App for ConversationPage {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.row().fill().gap(16.0).children(|ui| {
            // Left pane: main conversation scroll container
            ui.scroll().w(360.0).h_fill().p(16.0).children(|ui| {
                ui.column().w_fill().gap(12.0).children(|ui| {
                    self.p1 = ui.text("First paragraph").w_fill().selectable().response().rect();
                    self.p2 = ui.text("Second paragraph").w_fill().selectable().response().rect();
                    ui.flow().w_fill().gap(2.0).children(|ui| {
                        self.flow_start = ui.text("Use ").selectable().response().rect();
                        ui.row().px(4.0).children(|ui| {
                            ui.text("cargo test").mono().selectable();
                        });
                        self.flow_end = ui.text(" now.").selectable().response().rect();
                    });
                    ui.column().w_fill().gap(2.0).children(|ui| {
                        ui.row().w_fill().gap(0.0).children(|ui| {
                            self.code_l1_start = ui.text("fn").mono().selectable().response().rect();
                            ui.text(" ").mono().selectable();
                            ui.text("main()").mono().selectable();
                        });
                        ui.row().w_fill().gap(0.0).children(|ui| {
                            ui.text("    let").mono().selectable();
                            ui.text(" ").mono().selectable();
                            self.code_l2_end = ui.text("x = 1;").mono().selectable().response().rect();
                        });
                    });
                    ui.column().w_fill().gap(4.0).children(|ui| {
                        ui.row().w_fill().gap(20.0).children(|ui| {
                            self.table_r1c1 = ui.text("Key").w_fill().selectable().response().rect();
                            ui.text("Value").w_fill().selectable();
                        });
                        ui.row().w_fill().gap(20.0).children(|ui| {
                            ui.text("mode").w_fill().selectable();
                            self.table_r2c2 = ui.text("fast").w_fill().selectable().response().rect();
                        });
                    });
                });
            });
            // Right pane: separate sibling scroll container
            ui.scroll().w(200.0).h_fill().p(16.0).children(|ui| {
                self.side_p = ui.text("Side chat note").w_fill().selectable().response().rect();
            });
        });
    }
}

struct Driver<A> {
    target: Offscreen,
    ctx: Context,
    app: A,
    clipboard: Option<String>,
}

impl<A: App> Driver<A> {
    fn new(app: A, width: f32, height: f32) -> Self {
        let mut d = Self {
            target: Offscreen::new(width, height, 1.0).unwrap(),
            ctx: Context::new(Theme::light()),
            app,
            clipboard: None,
        };
        d.frames();
        d
    }

    fn frames(&mut self) {
        for _ in 0..2 {
            let output = self.ctx.frame(&mut self.target, &mut self.app);
            if output.clipboard.is_some() {
                self.clipboard = output.clipboard;
            }
        }
    }

    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        let input = &mut self.ctx.input;
        (input.touch, input.pointer, input.pressed, input.down) = (false, Some(from), true, true);
        self.frames();
        self.ctx.input.pointer = Some(to);
        self.frames();
        let input = &mut self.ctx.input;
        (input.released, input.down) = (true, false);
        self.frames();
    }

    fn copy(&mut self) -> Option<String> {
        self.clipboard = None;
        self.ctx.input.keys.push(Key::Copy);
        self.frames();
        self.clipboard.clone()
    }
}

#[test]
fn dragging_forward_and_backward_across_paragraphs_copies_all_lines() {
    let mut d = Driver::new(ConversationPage::default(), 640.0, 500.0);
    let p1 = d.app.p1;
    let p2 = d.app.p2;

    // Forward drag from start of p1 to end of p2.
    d.drag(
        (p1.x + 1.0, p1.y + p1.h * 0.5),
        (p2.right() - 1.0, p2.y + p2.h * 0.5),
    );
    assert_eq!(
        d.copy().as_deref(),
        Some("First paragraph\nSecond paragraph")
    );

    // Backward drag from end of p2 up to start of p1.
    d.drag(
        (p2.right() - 1.0, p2.y + p2.h * 0.5),
        (p1.x + 1.0, p1.y + p1.h * 0.5),
    );
    assert_eq!(
        d.copy().as_deref(),
        Some("First paragraph\nSecond paragraph")
    );
}

#[test]
fn dragging_across_inline_flow_joins_without_extra_newlines() {
    let mut d = Driver::new(ConversationPage::default(), 640.0, 500.0);
    let a = d.app.flow_start;
    let b = d.app.flow_end;

    d.drag(
        (a.x + 1.0, a.y + a.h * 0.5),
        (b.right() - 1.0, b.y + b.h * 0.5),
    );
    assert_eq!(d.copy().as_deref(), Some("Use cargo test now."));
}

#[test]
fn dragging_across_syntax_highlighted_code_joins_tokens_and_lines_properly() {
    let mut d = Driver::new(ConversationPage::default(), 640.0, 500.0);
    let a = d.app.code_l1_start;
    let b = d.app.code_l2_end;

    d.drag(
        (a.x + 1.0, a.y + a.h * 0.5),
        (b.right() - 1.0, b.y + b.h * 0.5),
    );
    assert_eq!(d.copy().as_deref(), Some("fn main()\n    let x = 1;"));
}

#[test]
fn dragging_across_table_separates_columns_with_tabs_and_rows_with_newlines() {
    let mut d = Driver::new(ConversationPage::default(), 640.0, 500.0);
    let a = d.app.table_r1c1;
    let b = d.app.table_r2c2;

    d.drag(
        (a.x + 1.0, a.y + a.h * 0.5),
        (b.right() - 1.0, b.y + b.h * 0.5),
    );
    assert_eq!(d.copy().as_deref(), Some("Key\tValue\nmode\tfast"));
}

#[test]
fn dragging_from_vertical_gap_between_paragraphs_selects_cleanly() {
    let mut d = Driver::new(ConversationPage::default(), 640.0, 500.0);
    let p1 = d.app.p1;
    let p2 = d.app.p2;
    let gap_y = (p1.bottom() + p2.y) * 0.5;

    d.drag((p1.x + 10.0, gap_y), (p2.right() - 1.0, p2.y + p2.h * 0.5));
    assert_eq!(d.copy().as_deref(), Some("Second paragraph"));
}

#[test]
fn dragging_in_main_scroll_does_not_bleed_into_sibling_scroll_pane() {
    let mut d = Driver::new(ConversationPage::default(), 640.0, 500.0);
    let p1 = d.app.p1;
    let side = d.app.side_p;

    // Start in main pane and drag right into the side pane.
    d.drag(
        (p1.x + 1.0, p1.y + p1.h * 0.5),
        (side.right() - 1.0, side.y + side.h * 0.5),
    );
    let copied = d.copy().unwrap_or_default();
    assert!(!copied.contains("Side chat note"), "copied bled into side pane: {copied:?}");
    assert!(copied.contains("First paragraph"), "expected main pane text: {copied:?}");
}

#[test]
fn shift_click_extends_selection_across_paragraphs_and_escape_clears() {
    let mut d = Driver::new(ConversationPage::default(), 640.0, 500.0);
    let p1 = d.app.p1;
    let p2 = d.app.p2;

    // Click at start of p1.
    {
        let input = &mut d.ctx.input;
        (input.pointer, input.pressed, input.down) = (Some((p1.x + 1.0, p1.y + p1.h * 0.5)), true, true);
    }
    d.frames();
    {
        let input = &mut d.ctx.input;
        (input.released, input.down) = (true, false);
    }
    d.frames();

    // Shift+Click at end of p2.
    {
        let input = &mut d.ctx.input;
        (input.pointer, input.pressed, input.down, input.shift) =
            (Some((p2.right() - 1.0, p2.y + p2.h * 0.5)), true, true, true);
    }
    d.frames();
    {
        let input = &mut d.ctx.input;
        (input.released, input.down, input.shift) = (true, false, false);
    }
    d.frames();
    assert_eq!(
        d.copy().as_deref(),
        Some("First paragraph\nSecond paragraph")
    );

    // Escape clears selection so Copy produces nothing.
    d.ctx.input.keys.push(Key::Escape);
    d.frames();
    assert_eq!(d.copy(), None);
}

#[derive(Default)]
struct LongScrollPage {
    first: Rect,
}

impl App for LongScrollPage {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.scroll().w(300.0).h(120.0).p(8.0).children(|ui| {
            ui.column().w_fill().gap(8.0).children(|ui| {
                for i in 0..20 {
                    let r = ui
                        .text(format!("Line {i:02}"))
                        .w_fill()
                        .selectable()
                        .response()
                        .rect();
                    if i == 0 {
                        self.first = r;
                    }
                }
            });
        });
    }
}

#[test]
fn dragging_below_scroll_viewport_auto_scrolls_and_extends_selection() {
    let mut d = Driver::new(LongScrollPage::default(), 320.0, 200.0);
    let first = d.app.first;

    // Press on Line 00 and drag below the 120px scroll viewport.
    {
        let input = &mut d.ctx.input;
        (input.pointer, input.pressed, input.down) =
            (Some((first.x + 1.0, first.y + first.h * 0.5)), true, true);
    }
    d.frames();

    // Advance several frames holding pointer below the viewport to trigger auto-scroll.
    let mut now = crate::platform::Instant::now();
    for _ in 0..10 {
        now += std::time::Duration::from_millis(50);
        let input = &mut d.ctx.input;
        input.time = Some(now);
        input.pointer = Some((first.x + 100.0, 180.0));
        d.frames();
    }
    {
        let input = &mut d.ctx.input;
        (input.released, input.down) = (true, false);
    }
    d.frames();

    let copied = d.copy().unwrap_or_default();
    assert!(copied.starts_with("Line 00\nLine 01"), "unexpected start: {copied:?}");
    assert!(
        copied.lines().count() > 5,
        "expected auto-scroll to select beyond initial viewport: {copied:?}"
    );
}
