use std::{
    path::Path,
    time::{Duration, Instant},
};

use cpui::{Context, Offscreen};

use super::questionnaire_parse::QUESTIONNAIRE_MARKER;
use crate::{
    app::Piazza,
    protocol::{Message, Request, ToolExec},
    skin,
    visual::{Preview, write_preview},
    visual_fixture::fixture,
};

fn snap(dir: &Path, name: &str, dark: bool, app: Piazza) {
    let (mut preview, mut ctx) = (Preview(app), Context::new(skin::theme(dark)));
    let mut target = Offscreen::new(1280.0, 820.0, 1.0).unwrap();
    let now = Instant::now();
    for frame in 0..12 {
        ctx.input.time = Some(now + Duration::from_millis(frame * 20));
        ctx.frame(&mut target, &mut preview);
    }
    let f = target.snapshot();
    write_preview(&dir.join(name), f.width, f.height, &f.pixels).unwrap();
}

pub fn rich_app() -> Piazza {
    let mut app = fixture(true);
    app.chat.messages.push(Message {
        role: "user".into(),
        text: "顺便帮我跑一下测试，把结果整理成表格。".into(),
        timestamp: Some(1_764_585_640_000),
        ..Message::default()
    });
    app.chat.messages.push(Message {
        role: "assistant".into(),
        text: "### 验证汇总\n\n> 表格只画横线，引用块使用左侧圆角竖条。\n\n| 模块 | 状态 | 耗时 |\n| --- | --- | --- |\n| ExchangeGroup | 通过 | 12ms |\n| FileChangeCard | 通过 | 8ms |".into(),
        error_message: Some(r#"429: {"type":"FreeUsageLimitError","message":"Rate limit exceeded. (request id: req_abc123)"}"#.into()),
        timestamp: Some(1_764_585_641_000),
        completed_at: Some("2025-12-01T10:40:53.000Z".into()),
        ..Message::default()
    });
    app
}

pub fn sample_question() -> Request {
    let json = r#"[{"question":"这个新功能要加在哪个项目里？","header":"目标项目","options":[{"label":"piazza","description":"C:/Users/admin/Desktop/piazza（当前主仓库）","recommended":true},{"label":"全新项目","description":"从零建目录"},{"label":"其他（我来指定路径）","description":"手动填写目录"}]},{"question":"需要包含哪些部分？","multiSelect":true,"options":[{"label":"UI 组件","description":"列表、表单与动效"},{"label":"后端接口","description":"RPC 与持久化"}]}]"#;
    Request {
        id: "req-q1".into(),
        method: "select".into(),
        title: format!("{QUESTIONNAIRE_MARKER}{json}"),
        ..Request::default()
    }
}

pub fn capture_chat_views(dir: &Path) {
    snap(dir, "dark-chat-full.ppm", true, rich_app());
    snap(dir, "light-chat-full.ppm", false, rich_app());
    let mut expanded = fixture(true);
    expanded.chat.ui.expanded_exchanges.insert(0);
    expanded
        .chat
        .ui
        .expanded_groups
        .insert("ex:0:p:0:g0".into());
    expanded.chat.ui.expanded_tools.insert("tc-2".into());
    snap(dir, "dark-chat-expanded.ppm", true, expanded);
    let (mut preview, mut ctx) = (Preview(rich_app()), Context::new(skin::theme(true)));
    let mut target = Offscreen::new(1280.0, 820.0, 1.0).unwrap();
    let now = Instant::now();
    for frame in 0..12 {
        ctx.input.time = Some(now + Duration::from_millis(frame * 20));
        ctx.frame(&mut target, &mut preview);
    }
    ctx.input.pointer = Some((308.0, 364.0));
    for frame in 12..24 {
        ctx.input.time = Some(now + Duration::from_millis(frame * 20));
        ctx.frame(&mut target, &mut preview);
    }
    assert!(preview.0.chat.ui.rail_hover.is_some());
    let f = target.snapshot();
    write_preview(
        &dir.join("dark-chat-rail-jump.ppm"),
        f.width,
        f.height,
        &f.pixels,
    )
    .unwrap();
    let mut streaming = fixture(true);
    streaming.chat.prompt = Some("继续排查一下右侧面板的 diff 展示".into());
    streaming.chat.ui.start_turn();
    streaming.chat.thinking_stream = "先检查 review_pane.rs\n正在比对 git diff 统计行数".into();
    streaming.chat.ui.push_live_tool(ToolExec {
        id: "live-1".into(),
        name: "bash".into(),
        summary: "cargo test --manifest-path src-native/Cargo.toml".into(),
        command_arg: Some("cargo test --manifest-path src-native/Cargo.toml".into()),
        running: true,
        ..ToolExec::default()
    });
    streaming.chat.ui.live_thinking_active = true;
    snap(dir, "dark-chat-streaming.ppm", true, streaming);
    let (mut qd, mut ql) = (fixture(true), fixture(true));
    qd.chat.requests.push_back(sample_question());
    ql.chat.requests.push_back(sample_question());
    snap(dir, "dark-chat-questionnaire.ppm", true, qd);
    snap(dir, "light-chat-questionnaire.ppm", false, ql);
    let mut editing = fixture(true);
    editing.chat.ui.editing_user = Some(0);
    editing.chat.ui.edit_draft = "把设置里的模型卡片改成按 provider 分组（带实时保存）".into();
    snap(dir, "dark-chat-user-edit.ppm", true, editing);
}
