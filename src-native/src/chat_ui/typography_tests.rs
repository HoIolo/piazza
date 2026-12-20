use crate::{
    skin,
    visual::{Preview, write_preview},
    visual_fixture::fixture,
};
use cpui::{Context, Offscreen};
use std::time::{Duration, Instant};

#[test]
fn multilingual_chat_typography() {
    for (name, dark, scale) in [
        ("light", false, 1.0),
        ("dark", true, 1.0),
        ("scaled", false, 1.5),
    ] {
        let mut app = fixture(true);
        app.chat.messages.truncate(2);
        app.chat.messages[0].text = "帮我看看 Windows 上的字体渲染和长会话滚动效果。".into();
        let reply = &mut app.chat.messages[1];
        reply.tools.clear();
        reply.text = "### 字体与显示效果\n\n本机 Codex 的 Windows 默认界面字体指向 Segoe UI，Piazza 原生版却优先选了这台电脑上的 SF Pro Text 和思源黑体。\n\n中文正文、English text 和数字 1234567890 应该清晰易读。\n\n- 检查 **浅色和深色主题** 下的字重与行间距。\n- 对比 Piazza 的侧栏、输入框和 `settings.json` 代码片段。\n\n```rust\nlet refresh_rate = 144;\nprintln!(\"Hello, 世界!\");\n```".into();
        let (mut preview, mut ctx) = (Preview(app), Context::new(skin::theme(dark)));
        let mut target = Offscreen::new(1056.0, 720.0, scale).unwrap();
        let start = Instant::now();
        for step in 0..12 {
            ctx.input.time = Some(start + Duration::from_millis(step * 40));
            ctx.frame(&mut target, &mut preview);
        }
        let frame = target.snapshot();
        assert_eq!(frame.width, (1056.0 * scale) as u32);
        if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
            write_preview(
                &std::path::Path::new(&dir).join(format!("type-{name}.ppm")),
                frame.width,
                frame.height,
                &frame.pixels,
            )
            .unwrap();
        }
    }
}

#[cfg(windows)]
#[test]
fn tooltip_coverage_follows_ink_across_window_themes() {
    use cpui::{App, Color, Ui};

    struct Tooltip;
    impl App for Tooltip {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column()
                .fill()
                .bg(Color::hex(0x1a1a1a))
                .center()
                .children(|ui| {
                    ui.text("上下文窗口 23% 已用")
                        .text_color(Color::hex(0xffffff));
                });
        }
    }
    let render = |dark| {
        let mut ctx = Context::new(skin::theme(dark));
        let mut target = Offscreen::new(196.0, 40.0, 1.0).unwrap();
        ctx.frame(&mut target, &mut Tooltip);
        target.snapshot().pixels.clone()
    };
    let light = render(false);
    let dark = render(true);
    assert!(light.iter().any(|p| (p & 0xff) > 150));
    assert_eq!(light.len(), dark.len());
    assert!(
        light == dark,
        "same ink and panel must produce the same glyph masks"
    );
}

#[test]
fn questionnaire_type_tracks_body_size() {
    let mut prev_width = 0.0;
    for (name, dark, scale, size) in [
        ("compact", false, 1.0, "compact"),
        ("light", false, 1.0, "default"),
        ("large", false, 1.0, "large"),
        ("dark", true, 1.0, "default"),
        ("scaled", false, 1.5, "default"),
    ] {
        let mut app = fixture(true);
        let mut request = super::visual_chat::sample_question();
        let data = r#"[{"question":"要把工作区副本保存在哪里？","options":[
            {"label":"移到 D 盘","description":"复制工作区数据约 40 GB，保留原始目录结构，完成后逐个核对文件。所有检查通过后再更新工作区路径。","recommended":true},
            {"label":"移到其他位置","description":"请选择一个具有足够空间的文件夹。"}
        ]}]"#;
        request.title = format!("{}{data}", super::questionnaire_parse::QUESTIONNAIRE_MARKER);
        app.chat.requests.push_back(request);
        app.chat.context_usage = Some((113_000, 500_000));
        let mut preview = Preview(app);
        let font = crate::skin_theme::font_size(size);
        let mut ctx = Context::new(skin::theme_with_scale(dark, font));
        let mut target = Offscreen::new(1200.0, 820.0, scale).unwrap();
        let now = Instant::now();
        let answer = "请先检查 D 盘可用空间，再保存副本";
        let mut start = 0.0;
        for frame in 0..20 {
            ctx.input.time = Some(now + Duration::from_millis(frame * 40));
            if frame == 7 {
                ctx.input.pointer = Some((425.0, 660.0));
            }
            (ctx.input.down, ctx.input.pressed, ctx.input.released) =
                (frame == 8, frame == 8, frame == 9);
            if frame == 10 {
                ctx.input.text.push_str(answer);
            }
            if frame == 12 && (dark || scale > 1.0) {
                ctx.input.pointer = Some((947.0, 773.0));
            }
            let out = ctx.frame(&mut target, &mut preview);
            if frame == 9 {
                start = out.ime_area.expect("custom answer focused").x;
            }
            if frame == 11 && !dark && scale == 1.0 {
                let width = out.ime_area.unwrap().x - start;
                assert!(width > prev_width, "answer width at {size}: {width}");
                prev_width = width;
            }
        }
        assert_eq!(preview.0.chat.ui.questionnaire.drafts[0].custom, answer);
        if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
            let f = target.snapshot();
            write_preview(
                &std::path::Path::new(&dir).join(format!("type-question-{name}.ppm")),
                f.width,
                f.height,
                &f.pixels,
            )
            .unwrap();
        }
    }
}
