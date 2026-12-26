use std::time::{Duration, Instant};

use cpui::{App, Context, Offscreen, Ui};

use super::{stream_reveal::StreamReveal, thinking};
use crate::{markdown, protocol::Message, skin, visual::Preview, visual_fixture::fixture};

struct RevealHarness {
    reveal: StreamReveal,
    text: String,
    streaming: bool,
    last_visible: String,
    last_mist: f32,
}

impl App for RevealHarness {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.reveal.begin_frame();
        let frame = self
            .reveal
            .advance(ui, "seg:0", &self.text, self.streaming, false);
        self.last_visible = frame.text.to_owned();
        self.last_mist = frame.mist_chars;
        ui.text(frame.text);
    }
}

#[test]
fn stream_reveal_paces_bursts_carries_mist_and_settles_on_finish() {
    let mut app = RevealHarness {
        reveal: StreamReveal::default(),
        text: "这是一段模型流式输出的测试文本，用来验证逐帧平滑展开和尾部的柔和透色渐变效果。".into(),
        streaming: true,
        last_visible: String::new(),
        last_mist: 0.0,
    };
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(640.0, 200.0, 1.0).unwrap();
    let t0 = Instant::now();

    ctx.input.time = Some(t0);
    let out0 = ctx.frame(&mut target, &mut app);
    assert!(out0.repaint);
    assert!(app.last_visible.chars().count() < app.text.chars().count());

    let mut saw_mid_mist = false;
    for step in 1..25 {
        ctx.input.time = Some(t0 + Duration::from_millis(step * 16));
        let out = ctx.frame(&mut target, &mut app);
        if app.last_mist > 2.0 && app.last_visible.chars().count() < app.text.chars().count() {
            saw_mid_mist = true;
            assert!(out.repaint);
        }
    }
    assert!(saw_mid_mist, "expected progressive reveal with misty tail");

    app.streaming = false;
    let mut settled = false;
    for step in 25..90 {
        ctx.input.time = Some(t0 + Duration::from_millis(step * 16));
        let out = ctx.frame(&mut target, &mut app);
        if app.last_visible == app.text && app.last_mist <= 0.001 && !out.repaint {
            settled = true;
            break;
        }
    }
    assert!(settled, "stream reveal should settle cleanly with zero repaint");
}

#[test]
fn non_streaming_and_reduced_motion_render_immediately_without_mist() {
    let mut app = RevealHarness {
        reveal: StreamReveal::default(),
        text: "历史消息直接完整显示，不重新打字也不带遮罩。".into(),
        streaming: false,
        last_visible: String::new(),
        last_mist: 99.0,
    };
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(640.0, 200.0, 1.0).unwrap();
    let out = ctx.frame(&mut target, &mut app);
    assert_eq!(app.last_visible, app.text);
    assert_eq!(app.last_mist, 0.0);
    assert!(!out.repaint);

    let mut reduced_theme = skin::theme(true);
    reduced_theme.motion = 0.0;
    let mut reduced_ctx = Context::new(reduced_theme);
    app.streaming = true;
    let out2 = reduced_ctx.frame(&mut target, &mut app);
    assert_eq!(app.last_visible, app.text);
    assert_eq!(app.last_mist, 0.0);
    assert!(!out2.repaint);
}

#[test]
fn thinking_latest_line_keeps_stable_key_across_same_line_deltas() {
    let (s1, t1) = thinking::latest_line("先检查");
    let (s2, t2) = thinking::latest_line("先检查渲染管线");
    let (s3, t3) = thinking::latest_line("先检查渲染管线\n   \n");
    assert_eq!((s1, t1), (0, "先检查"));
    assert_eq!((s2, t2), (0, "先检查渲染管线"));
    assert_eq!((s3, t3), (0, "先检查渲染管线"));

    let (s4, t4) = thinking::latest_line("先检查渲染管线\n再验证");
    let (s5, t5) = thinking::latest_line("先检查渲染管线\n再验证文字透明度");
    assert!(s4 > s1);
    assert_eq!(s4, s5);
    assert_eq!(t4, "再验证");
    assert_eq!(t5, "再验证文字透明度");
}

#[test]
fn streaming_markdown_and_thinking_render_cleanly_without_caret() {
    let mut app = fixture(true);
    app.chat.prompt = Some("解释一下这次优化的效果".into());
    app.chat.ui.start_turn();
    app.chat.thinking_stream = "先检查文字输出平滑度\n再核对思考预览行不会在每个字符跳动".into();
    app.chat.ui.live_thinking_active = true;

    let (mut pv, mut ctx) = (Preview(app), Context::new(skin::theme(true)));
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let t0 = Instant::now();
    for step in 0..8 {
        ctx.input.time = Some(t0 + Duration::from_millis(step * 16));
        assert!(ctx.frame(&mut target, &mut pv).repaint);
    }

    pv.0.chat.ui.live_thinking_active = false;
    pv.0.chat.stream = "这是一段**正在流式输出**的回复，包含 `TextFade` 柔雾效果。\n\n- 移除了末尾的竖线光标\n- 文本逐帧平滑推进".into();
    pv.0.chat.ui.push_live_text(&pv.0.chat.stream.clone());
    for step in 8..22 {
        ctx.input.time = Some(t0 + Duration::from_millis(step * 16));
        ctx.frame(&mut target, &mut pv);
    }

    // Completed static markdown renders cleanly without panic or leftover caret state.
    let mut static_app = fixture(false);
    static_app.chat.messages.push(Message {
        role: "assistant".into(),
        text: "普通段落与 `inline` 代码。".into(),
        ..Message::default()
    });
    let (mut pv2, mut ctx2) = (Preview(static_app), Context::new(skin::theme(false)));
    for step in 0..16 {
        ctx2.input.time = Some(t0 + Duration::from_millis(step * 20));
        ctx2.frame(&mut target, &mut pv2);
    }
    let _ = markdown::ui;
}

#[test]
fn openai_thinking_without_summary_renders_thinking_state_and_clears_on_text() {
    let mut app = fixture(false);
    app.chat.prompt = Some("用 OpenAI 思考一下".into());
    app.chat.ui.start_turn();
    crate::chat_ui::rpc::apply_stream_event(&mut app.chat, crate::protocol::Event::AgentStart);
    crate::chat_ui::rpc::apply_stream_event(&mut app.chat, crate::protocol::Event::AssistantStart);
    crate::chat_ui::rpc::apply_stream_event(&mut app.chat, crate::protocol::Event::ThinkingStart);

    assert!(app.chat.ui.live_thinking_active);
    assert!(app.chat.thinking_stream.is_empty());
    let live = crate::chat_ui::exchange_tools::build_live_assistant(&app.chat)
        .expect("summary-less thinking_start must still build a live assistant message");
    assert!(live.live_thinking);
    assert!(live.thinking.is_empty());

    let exchanges = crate::chat_ui::exchange::group_into_exchanges(&app.chat);
    let last = exchanges.last().expect("live exchange");
    let meta = last.meta(true, false, false, Some(3_000), None);
    assert!(meta.responded, "thinking_start should switch status from 等待回复 to 处理中");

    // Offscreen render should animate the shimmering `正在思考` indicator without panic.
    let (mut pv, mut ctx) = (Preview(app), Context::new(skin::theme(false)));
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let t0 = Instant::now();
    ctx.input.time = Some(t0);
    assert!(ctx.frame(&mut target, &mut pv).repaint);

    // When visible text begins streaming (even if a proxy omits thinking_end), thinking clears cleanly.
    crate::chat_ui::rpc::apply_stream_event(
        &mut pv.0.chat,
        crate::protocol::Event::Text("最终回答".into()),
    );
    assert!(!pv.0.chat.ui.live_thinking_active);
}

#[cfg(windows)]
#[test]
#[ignore = "captures misty stream and thinking previews into PIAZZA_STREAM_PREVIEW"]
fn capture_stream_mist_previews() {
    let dir = std::path::PathBuf::from(
        std::env::var("PIAZZA_STREAM_PREVIEW").expect("set PIAZZA_STREAM_PREVIEW"),
    );
    std::fs::create_dir_all(&dir).unwrap();

    for (name, dark) in [("stream-mist-dark.png", true), ("stream-mist-light.png", false)] {
        let mut app = fixture(dark);
        app.chat.prompt = Some("帮我把模型输出改得更丝滑一点".into());
        app.chat.ui.start_turn();
        app.chat.ui.live_thinking_active = false;

        let (mut pv, mut ctx) = (Preview(app), Context::new(skin::theme(dark)));
        let t0 = Instant::now();
        let mut target = Offscreen::new(1100.0, 720.0, 2.0).unwrap();
        let chunks = [
            "优化完成后，回复文本会按屏幕刷新率**逐帧平滑展开**，不再出现一整块突然跳出来的生硬感。\n\n",
            "同时去掉了末尾闪烁的竖线输入标，在最新输出的文字前端带上一层柔和透色的 ",
            "`TextFade` 蒙雾过渡，让阅读视线顺着文字自然向前流动，观感轻盈自然。",
        ];
        let mut f = 0u64;
        for (ci, chunk) in chunks.iter().enumerate() {
            pv.0.chat.stream.push_str(chunk);
            pv.0.chat.ui.push_live_text(chunk);
            let steps = if ci == chunks.len() - 1 { 10 } else { 14 };
            for _ in 0..steps {
                ctx.input.time = Some(t0 + Duration::from_millis(f * 16));
                ctx.frame(&mut target, &mut pv);
                f += 1;
            }
        }
        let snap = target.snapshot();
        write_png(&dir.join(name), snap.width, snap.height, &snap.pixels);
    }

    for (name, dark) in [("thinking-dark.png", true), ("thinking-light.png", false)] {
        let mut app = fixture(dark);
        app.chat.prompt = Some("检查思考文本刷新动画".into());
        app.chat.ui.start_turn();
        app.chat.ui.live_thinking_active = true;
        let (mut pv, mut ctx) = (Preview(app), Context::new(skin::theme(dark)));
        let t0 = Instant::now();
        let mut target = Offscreen::new(1100.0, 720.0, 2.0).unwrap();
        let line = "第一行已经看完\n正在比对当前流式输出文字的柔雾边缘与思考预览行的平滑衔接，确保长文本能够自然跟随最新输出而不会反复闪烁";
        pv.0.chat.thinking_stream = "第一行已经看完\n正在比对".into();
        let mut f = 0u64;
        for _ in 0..12 {
            ctx.input.time = Some(t0 + Duration::from_millis(f * 16));
            ctx.frame(&mut target, &mut pv);
            f += 1;
        }
        pv.0.chat.thinking_stream = line.into();
        for _ in 0..24 {
            ctx.input.time = Some(t0 + Duration::from_millis(f * 16));
            ctx.frame(&mut target, &mut pv);
            f += 1;
        }
        let snap = target.snapshot();
        write_png(&dir.join(name), snap.width, snap.height, &snap.pixels);
    }
}

#[cfg(windows)]
fn write_png(path: &std::path::Path, w: u32, h: u32, pixels: &[u32]) {
    let file = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().unwrap();
    let mut rgba = Vec::with_capacity(pixels.len() * 4);
    for &p in pixels {
        rgba.push(((p >> 16) & 0xff) as u8);
        rgba.push(((p >> 8) & 0xff) as u8);
        rgba.push((p & 0xff) as u8);
        rgba.push(0xff);
    }
    writer.write_image_data(&rgba).unwrap();
}
