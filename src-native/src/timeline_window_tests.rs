use cpui::{App, Context, Offscreen, Ui};

use super::HistoryWindow;
use crate::{chat::Chat, protocol::Message, skin, timeline};

#[test]
fn scrolling_prepends_twenty_rows_without_moving_the_reading_position() {
    #[derive(Default)]
    struct Thread {
        history: HistoryWindow,
        offset: f32,
        active: usize,
    }

    impl App for Thread {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let start = self.history.start(65);
            let mut rows = Vec::new();
            let (_, scroll) = ui
                .scroll()
                .stick_to_bottom()
                .w(960.0)
                .h(600.0)
                .children_with_response(|ui| {
                    for index in start..65 {
                        ui.key(index, |ui| {
                            let (_, row) = ui.row().w_fill().h(50.0).children_with_response(|ui| {
                                ui.text(format!("第 {index} 轮"));
                            });
                            rows.push(row.rect());
                        });
                    }
                });
            self.active = self.history.update(ui, &scroll, start, &rows);
            self.offset = ui
                .scroll_metrics(&scroll)
                .map_or(0.0, |(offset, _, _)| offset);
        }
    }

    let mut thread = Thread::default();
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(960.0, 600.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut thread);
    assert_eq!(thread.history.start(65), 45);
    assert_eq!(thread.offset, 400.0);

    ctx.input.pointer = Some((500.0, 300.0));
    ctx.input.scroll = -300.0;
    ctx.frame(&mut target, &mut thread);
    ctx.frame(&mut target, &mut thread);
    assert_eq!(thread.history.start(65), 25);
    assert_eq!(thread.offset, 1100.0);
    assert_eq!(thread.active, 47);
}

#[test]
fn oldest_rail_tick_opens_history_outside_the_initial_window() {
    struct Thread(Chat);

    impl App for Thread {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            timeline::ui_in_stage(&mut self.0, ui, 760.0, 960.0);
        }
    }

    let mut app = Thread(Chat::default());
    for index in 0..65 {
        for role in ["user", "assistant"] {
            app.0.messages.push(Message {
                role: role.into(),
                text: format!("{role} message {index}"),
                ..Message::default()
            });
        }
    }
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(true)
    });
    let mut target = Offscreen::new(960.0, 620.0, 1.0).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    assert_eq!(app.0.ui.history.start(65), 45);

    ctx.input.pointer = Some((28.0, 51.0));
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.0.ui.rail_hover, Some(0));

    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.frame(&mut target, &mut app);
    ctx.input.down = false;
    ctx.input.released = true;
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    assert_eq!(app.0.ui.history.start(65), 0);
    assert!(app.0.ui.history.jump.is_none());
    assert_eq!(app.0.ui.history.reading_offset, Some(0.0));
}

#[test]
fn full_history_preserves_distance_from_bottom_after_scrolling_in_preview() {
    struct Thread(HistoryWindow, usize, f32);
    impl App for Thread {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let mut rects = Vec::new();
            let (_, scroll) = ui
                .scroll()
                .stick_to_bottom()
                .w(960.0)
                .h(600.0)
                .children_with_response(|ui| {
                    for _ in 0..self.1 {
                        let (_, row) = ui.row().w_fill().h(100.0).children_with_response(|_| {});
                        rects.push(row.rect());
                    }
                });
            self.0.update(ui, &scroll, 0, &rects);
            if let Some((offset, height, extent)) = ui.scroll_metrics(&scroll) {
                self.2 = extent - height - offset;
            }
        }
    }
    let mut thread = Thread(HistoryWindow::default(), 12, 0.0);
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(960.0, 600.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut thread);
    ctx.input.pointer = Some((500.0, 300.0));
    ctx.input.scroll = -120.0;
    ctx.frame(&mut target, &mut thread);
    ctx.frame(&mut target, &mut thread);
    assert_eq!(thread.2, 120.0);
    let preview = std::mem::take(&mut thread.0);
    thread.0.adopt_preview(&preview);
    thread.1 = 20;
    for _ in 0..3 {
        ctx.frame(&mut target, &mut thread);
    }
    assert_eq!(thread.2, 120.0);
}

#[test]
fn above_viewport_async_height_growth_keeps_reading_position_pinned() {
    struct DynamicThread {
        history: HistoryWindow,
        extra_height: f32,
        row25_y: f32,
    }
    impl App for DynamicThread {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let mut rects = Vec::new();
            let (_, scroll) = ui
                .scroll()
                .stick_to_bottom()
                .w(960.0)
                .h(600.0)
                .children_with_response(|ui| {
                    for i in 0..40 {
                        let h = if i == 10 { 80.0 + self.extra_height } else { 80.0 };
                        ui.key(i, |ui| {
                            let (_, row) = ui.row().w_fill().h(h).children_with_response(|_| {});
                            rects.push(row.rect());
                        });
                    }
                });
            self.history.update(ui, &scroll, 0, &rects);
            self.row25_y = rects[25].y;
        }
    }

    let mut thread = DynamicThread {
        history: HistoryWindow::default(),
        extra_height: 0.0,
        row25_y: 0.0,
    };
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(960.0, 600.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut thread);
    // Scroll up into the middle of the thread so row 10 is above the viewport and row 25 is visible.
    ctx.input.pointer = Some((500.0, 300.0));
    ctx.input.scroll = -700.0;
    ctx.frame(&mut target, &mut thread);
    ctx.frame(&mut target, &mut thread);
    let before_y = thread.row25_y;
    assert!(before_y > 0.0 && before_y < 600.0, "row 25 should be visible: {before_y}");

    // Simulate an image in row 10 (above the viewport) finishing async decode (+160px).
    thread.extra_height = 160.0;
    ctx.frame(&mut target, &mut thread);
    assert!(
        (thread.row25_y - before_y).abs() < 0.5,
        "reading position jumped after above-viewport height growth: before={before_y}, after={}",
        thread.row25_y
    );
}

#[test]
fn rich_markdown_upward_scroll_prepends_without_visual_jump() {
    struct RichThread(Chat);
    impl App for RichThread {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            timeline::ui_in_stage(&mut self.0, ui, 720.0, 1280.0);
        }
    }

    let mut chat = Chat::default();
    for index in 0..65 {
        chat.messages.push(Message {
            role: "user".into(),
            text: format!("第 {index} 轮提问：检查长文本折行与分页前插锚点"),
            timestamp: Some(1_000 + index as u64 * 10),
            ..Message::default()
        });
        chat.messages.push(Message {
            role: "assistant".into(),
            text: format!(
                "### 第 {index} 轮回复\n\n\
                 这是一段足够长以便在 720px 与 1280px 宽度下产生明显折行行数差异的中文 Markdown 段落，\
                 用于验证前插 20 轮历史记录时首遍就会按准确的正文宽度排版，\
                 不会先按整窗宽度算矮高度、再把画面往下猛跳一截。\n\n\
                 - 要点 A：验证多行列表项在第 {index} 轮中的高度稳定性。\n\
                 - 要点 B：验证向上连续滚轮跨过分页边界时的无感衔接。"
            ),
            timestamp: Some(1_005 + index as u64 * 10),
            ..Message::default()
        });
    }

    let mut app = RichThread(chat);
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(true)
    });
    let mut target = Offscreen::new(1280.0, 720.0, 1.0).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    assert_eq!(app.0.ui.history.start(65), 45);

    ctx.input.pointer = Some((640.0, 360.0));
    let mut prev_start = app.0.ui.history.start(65);
    let mut saw_prepend = false;
    for step in 0..200 {
        let prev_offset = app.0.ui.history.last_offset;
        let prev_extent = app.0.ui.history.last_extent.unwrap_or(0.0);
        ctx.input.scroll = -180.0;
        ctx.frame(&mut target, &mut app);
        let cur_start = app.0.ui.history.start(65);
        let cur_offset = app.0.ui.history.last_offset;
        let cur_extent = app.0.ui.history.last_extent.unwrap_or(0.0);
        if cur_start < prev_start {
            saw_prepend = true;
            // After prepending older turns, offset must compensate the full added height
            // (minus the user's -180px upward wheel step) within 1.5px — zero jump!
            let expected = (prev_offset - 180.0 + (cur_extent - prev_extent)).max(0.0);
            assert!(
                (cur_offset - expected).abs() < 1.5,
                "prepend jump at step {step}: prev_start={prev_start} cur_start={cur_start} prev_offset={prev_offset} cur_offset={cur_offset} expected={expected} extent_delta={}",
                cur_extent - prev_extent
            );
            prev_start = cur_start;
        }
        if cur_start == 0 && cur_offset <= 1.0 {
            break;
        }
    }
    assert!(saw_prepend, "should have crossed at least one prepend boundary");
    assert_eq!(app.0.ui.history.start(65), 0);
}

#[test]
fn png_header_dimension_peek_matches_real_dimensions() {
    let dims = crate::markdown_media::peek_image_dimensions(include_bytes!("../icons/128x128.png"));
    assert_eq!(dims, Some((128, 128)));
}

#[test]
fn shift_scroll_offset_preserves_reading_position_without_cancelling_glide() {
    use std::time::{Duration, Instant};

    struct SmoothThread {
        history: HistoryWindow,
        offset: f32,
        start: usize,
    }
    impl App for SmoothThread {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let start = self.history.start(65);
            self.start = start;
            let mut rows = Vec::new();
            let (_, scroll) = ui
                .scroll()
                .stick_to_bottom()
                .w(960.0)
                .h(600.0)
                .children_with_response(|ui| {
                    for index in start..65 {
                        ui.key(index, |ui| {
                            let (_, row) = ui.row().w_fill().h(60.0).children_with_response(|_| {});
                            rows.push(row.rect());
                        });
                    }
                });
            self.history.update(ui, &scroll, start, &rows);
            self.offset = ui.scroll_metrics(&scroll).map_or(0.0, |(o, _, _)| o);
        }
    }

    let mut thread = SmoothThread {
        history: HistoryWindow::default(),
        offset: 0.0,
        start: 45,
    };
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(960.0, 600.0, 1.0).unwrap();
    let t0 = Instant::now();
    ctx.input.time = Some(t0);
    ctx.frame(&mut target, &mut thread);
    assert_eq!(thread.start, 45);
    assert_eq!(thread.offset, 600.0);

    // Scroll slightly past threshold (LOAD_THRESHOLD = 640 -> offset = 560 triggers prepend of 20 rows = +1200px).
    ctx.input.pointer = Some((500.0, 300.0));
    ctx.input.time = Some(t0 + Duration::from_millis(16));
    ctx.input.scroll = -40.0;
    ctx.frame(&mut target, &mut thread);
    assert_eq!(thread.start, 25);
    assert!(
        (thread.offset - 1760.0).abs() < 1.0,
        "prepend must settle in the very same frame without jumping (offset={})",
        thread.offset
    );
}
