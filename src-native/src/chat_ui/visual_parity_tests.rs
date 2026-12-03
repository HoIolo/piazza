#[path = "visual_parity_capture.rs"]
mod capture;

use cpui::{Context, Offscreen};

use super::types::MessageSegment;
use crate::{
    app::Piazza,
    protocol::{Message, ToolExec},
    skin,
    visual::Preview,
    visual_fixture::fixture,
};

fn msg(role: &str, text: &str) -> Message {
    Message {
        role: role.into(),
        text: text.into(),
        ..Default::default()
    }
}

fn seg(id: &str, name: &str, summary: &str) -> MessageSegment {
    MessageSegment {
        kind: "toolCall".into(),
        id: id.into(),
        name: name.into(),
        summary: summary.into(),
        args_json:
            serde_json::json!({ (if name == "bash" { "command" } else { "path" }): summary })
                .to_string(),
        ..Default::default()
    }
}

fn res(id: &str, name: &str, err: bool) -> Message {
    Message {
        role: "toolResult".into(),
        tool_call_id: Some(id.into()),
        tool_name: Some(name.into()),
        is_error: err,
        text: if err { "exit 1" } else { "ok" }.into(),
        ..Default::default()
    }
}

fn long_bash_app() -> Piazza {
    let mut app = fixture(true);
    let cmd = "cd /e/Projects/glassfence && powershell -NoProfile -ExecutionPolicy Bypass -File E:\\Projects\\glassfence\\scripts\\restore-icons.ps1 --verify --restore-layout";
    let mut call = msg("assistant", "");
    call.segments = vec![
        seg("b1", "bash", cmd),
        seg(
            "w1",
            "write",
            r"E:\Projects\glassfence\scripts\restore-icons.ps1",
        ),
        seg("b2", "bash", cmd),
    ];
    let reply = msg(
        "assistant",
        "注册表没写过任何东西（没做 Run 键，也没改桌面图标设置），桌面已恢复成你原来的样子。",
    );
    app.chat.messages = vec![
        msg("user", "帮我清理并恢复桌面图标"),
        call,
        res("b1", "bash", false),
        res("w1", "write", false),
        res("b2", "bash", true),
        reply,
    ];
    app.title = "桌面整理方案".into();
    app.chat.ui.expanded_exchanges.insert(0);
    app.chat.ui.expanded_groups.insert("ex:0:p:0:g0".into());
    app
}

fn skeleton_app() -> Piazza {
    let mut app = fixture(true);
    app.chat.messages.clear();
    app.selected = Some("/tmp/s1.jsonl".into());
    app.chat.loading_history = true;
    app
}

fn live_tool_app() -> Piazza {
    let mut live = fixture(true);
    live.chat.prompt = Some("检查状态".into());
    live.chat.ui.start_turn();
    live.chat.thinking_stream = "第一行思考\n第二行思考".into();
    live.chat.ui.live_thinking_active = true;
    live.chat.ui.push_live_tool(ToolExec {
        id: "t-live".into(),
        name: "bash".into(),
        summary: "cargo test".into(),
        running: true,
        ..Default::default()
    });
    live
}

#[test]
fn skeleton_shimmer_and_reveal_animate_continuously() {
    let (mut pv, mut ctx) = (Preview(skeleton_app()), Context::new(skin::theme(true)));
    let mut t = Offscreen::new(1280.0, 820.0, 1.0).unwrap();
    assert!(ctx.frame(&mut t, &mut pv).repaint);
    let (mut pv2, mut ctx2) = (Preview(live_tool_app()), Context::new(skin::theme(true)));
    assert!(ctx2.frame(&mut t, &mut pv2).repaint);
    let mut exp = long_bash_app();
    exp.chat.ui.expanded_groups.clear();
    let (mut pv3, mut ctx3) = (Preview(exp), Context::new(skin::theme(true)));
    for _ in 0..4 {
        ctx3.frame(&mut t, &mut pv3);
    }
    pv3.0.chat.ui.expanded_groups.insert("ex:0:p:0:g0".into());
    assert!(ctx3.frame(&mut t, &mut pv3).repaint);
}
