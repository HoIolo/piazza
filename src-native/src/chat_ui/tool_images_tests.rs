use super::*;
use crate::{
    chat::Chat, chat_ui::exchange_tools, protocol, visual::Preview, visual_fixture::fixture,
};
use base64::Engine;
use cpui::{App, Context, Key, Offscreen};

fn sample() -> MessageImage {
    let png = include_bytes!("../../icons/128x128.png");
    MessageImage {
        history_ref: None,
        mime_type: "image/png".into(),
        data: base64::engine::general_purpose::STANDARD.encode(png).into(),
    }
}

fn tool(id: &str, name: &str, count: usize) -> ToolExec {
    ToolExec {
        id: id.into(),
        name: name.into(),
        summary: if name == "bash" {
            "git status".into()
        } else {
            "README.md".into()
        },
        images: vec![sample(); count],
        ..Default::default()
    }
}

#[test]
fn adjacent_reads_and_screenshots_form_their_own_group() {
    let cmd = tool("a", "bash", 0);
    let read = tool("b", "read", 1);
    let shot = tool("c", "mcp__computer_use__get_window_state", 2);
    let mut failed = tool("d", "read", 1);
    failed.is_error = true;
    let entries = [&cmd, &read, &shot, &failed, &read];
    let split: Vec<_> = groups(&entries)
        .map(|g| (has_images(g[0]), g.len()))
        .collect();
    assert_eq!(split, [(false, 1), (true, 2), (false, 1), (true, 1)]);
}

#[test]
fn live_and_history_restore_the_same_image() {
    let mut chat = Chat::default();
    let start = r#"{"type":"tool_execution_start","toolCallId":"a","toolName":"read","args":{}}"#;
    let end = r#"{"type":"tool_execution_end","toolCallId":"a","result":{"content":[{"type":"text","text":"Read image file"},{"type":"image","data":"AAAA","mimeType":"image/jpeg"}]}}"#;
    for line in [start, end] {
        chat.handle(protocol::parse(line).unwrap());
    }
    let messages = serde_json::from_str::<Vec<protocol::Message>>(
        r#"[
        {"role":"assistant","segments":[{"kind":"toolCall","id":"a","name":"read"}]},
        {"role":"toolResult","toolCallId":"a","images":[{"mimeType":"image/jpeg","data":"AAAA"}]}
    ]"#,
    )
    .unwrap();
    let restored = exchange_tools::restore_tools(&messages, &Default::default());
    assert_eq!(restored["a"].images.len(), 1);
    assert_eq!(chat.ui.live_tools["a"].images, restored["a"].images);
}

#[test]
fn images_toggle_separately_and_open_in_lightbox() {
    struct Row(UiState, ToolExec);
    impl App for Row {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.0.begin_frame();
            render_groups(ui, &mut self.0, "test", &[&self.1], None);
        }
    }
    let mut row = Row(UiState::default(), tool("r", "read", 1));
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(420.0, 200.0, 1.0).unwrap();
    // Collapsed by default until toggled open.
    ctx.frame(&mut target, &mut row);
    assert!(row.0.expanded_images.is_empty());
    for key in [Some(Key::Tab), Some(Key::Enter)] {
        ctx.input.keys.extend(key);
        ctx.frame(&mut target, &mut row);
    }
    assert!(row.0.expanded_images.contains("images:r"));
    assert!(row.0.expanded_groups.is_empty() && row.0.expanded_tools.is_empty());
    // Pressing Enter again collapses it back.
    ctx.input.keys.push(Key::Enter);
    ctx.frame(&mut target, &mut row);
    assert!(row.0.expanded_images.is_empty());
    // Expand again and click the thumbnail to open the lightbox.
    ctx.input.keys.push(Key::Enter);
    ctx.frame(&mut target, &mut row);
    assert!(row.0.expanded_images.contains("images:r"));
    ctx.input.pointer = Some((60.0, 64.0));
    ctx.frame(&mut target, &mut row);
    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.frame(&mut target, &mut row);
    ctx.input.down = false;
    ctx.input.released = true;
    ctx.frame(&mut target, &mut row);
    assert!(crate::image_lightbox::is_open());
}

#[test]
fn tool_gallery_opens_at_clicked_image_and_navigates_across_results() {
    struct Row(UiState, [ToolExec; 2]);
    impl App for Row {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.0.begin_frame();
            render_groups(ui, &mut self.0, "test", &[&self.1[0], &self.1[1]], None);
            crate::image_lightbox::render(ui);
        }
    }
    let mut row = Row(
        UiState::default(),
        [tool("a", "read", 1), tool("b", "read", 2)],
    );
    row.0.expanded_images.insert("images:a".into());
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(640.0, 400.0, 1.0).unwrap();
    let mut frame = |ctx: &mut Context| {
        ctx.frame(&mut target, &mut row);
    };
    frame(&mut ctx);
    let mut click = |ctx: &mut Context, point| {
        ctx.input.pointer = Some(point);
        frame(ctx);
        ctx.input.down = true;
        ctx.input.pressed = true;
        frame(ctx);
        ctx.input.down = false;
        ctx.input.released = true;
        frame(ctx);
        frame(ctx);
    };
    let check = |ctx: &mut Context, page: &str| {
        assert!(crate::image_lightbox::is_open());
        let tree = ctx.accessibility();
        let has = |text| {
            tree.nodes
                .iter()
                .any(|(_, n)| n.value() == Some(text) || n.label() == Some(text))
        };
        assert!(has(page), "missing page counter {page}");
        assert_eq!(has("上一张"), page != "1 / 3");
        assert_eq!(has("下一张"), page != "3 / 3");
    };
    click(&mut ctx, (180.0, 64.0));
    check(&mut ctx, "2 / 3");
    let edge = skin::layout().gutter + 18.0;
    click(&mut ctx, (edge, 200.0));
    check(&mut ctx, "1 / 3");
    click(&mut ctx, (640.0 - edge, 200.0));
    check(&mut ctx, "2 / 3");
    for (key, page) in [
        (Key::Right, "3 / 3"),
        (Key::Right, "3 / 3"),
        (Key::Left, "2 / 3"),
    ] {
        ctx.input.keys.push(key);
        frame(&mut ctx);
        frame(&mut ctx);
        check(&mut ctx, page);
    }
    if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
        let f = target.snapshot();
        crate::visual::write_preview(
            &std::path::Path::new(&dir).join("tool-gallery.ppm"),
            f.width,
            f.height,
            &f.pixels,
        )
        .unwrap();
    }
    ctx.input.keys.push(Key::Escape);
    ctx.frame(&mut target, &mut row);
    assert!(!crate::image_lightbox::is_open());
}

#[test]
#[ignore = "saves a CPUI preview in PIAZZA_NATIVE_PREVIEW"]
fn capture_tool_images() {
    let mut pv = Preview(fixture(true));
    pv.0.chat.messages.clear();
    pv.0.chat.prompt = Some("查看图片并检查运行结果".into());
    pv.0.chat.ui.start_turn();
    pv.0.sidebar.toggle_project("piazza");
    for entry in [
        tool("a", "bash", 0),
        tool("b", "read", 0),
        tool("c", "read", 1),
        tool("d", "bash", 0),
        tool("e", "read", 2),
    ] {
        pv.0.chat.ui.push_live_tool(entry);
    }
    pv.0.chat.ui.turn_started_at =
        Some(std::time::Instant::now() - std::time::Duration::from_secs(318));
    pv.0.chat.handle(protocol::Event::CompactionStart);
    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(1100.0, 760.0, 1.0).unwrap();
    for _ in 0..22 {
        ctx.frame(&mut target, &mut pv);
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    let f = target.snapshot();
    let out = std::env::var("PIAZZA_NATIVE_PREVIEW").unwrap();
    crate::visual::write_preview(
        &std::path::Path::new(&out).join("images.ppm"),
        f.width,
        f.height,
        &f.pixels,
    )
    .unwrap();
}
