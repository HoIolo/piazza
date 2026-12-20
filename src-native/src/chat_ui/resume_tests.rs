use super::{
    exchange::group_into_exchanges,
    rpc_actions::apply_stream_event,
    types::{Message, MessageSegment, ToolExec},
};
use crate::{chat::Chat, protocol::Event, skin, visual::Preview, visual_fixture::fixture};
use std::time::{Duration, Instant};

fn interrupted() -> Chat {
    let mut chat = Chat::default();
    chat.messages.push(Message {
        role: "user".into(),
        text: "检查项目中的文件".into(),
        ..Default::default()
    });
    chat.messages.push(Message {
        role: "assistant".into(),
        segments: (0..106)
            .map(|i| MessageSegment {
                kind: "toolCall".into(),
                id: format!("old-{i}"),
                name: if i == 0 { "read" } else { "bash" }.into(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    });
    chat.messages.push(Message {
        role: "assistant".into(),
        stop_reason: Some("aborted".into()),
        error_message: Some("Request aborted".into()),
        thinking: "old".into(),
        ..Default::default()
    });
    apply_stream_event(&mut chat, Event::AgentStart);
    chat
}

fn tools(chat: &mut Chat) {
    for i in 0..7 {
        let id = format!("new-{i}");
        apply_stream_event(
            chat,
            Event::ToolStart(ToolExec {
                name: "bash".into(),
                id: id.clone(),
                running: true,
                ..Default::default()
            }),
        );
        apply_stream_event(
            chat,
            Event::ToolEnd {
                id,
                images: Vec::new(),
                output: String::new(),
                is_error: i < 3,
                meta: Default::default(),
            },
        );
    }
}

#[test]
fn continued_session_has_one_live_preview_and_no_empty_process_row() {
    let mut chat = interrupted();
    apply_stream_event(&mut chat, Event::Thinking("live".into()));
    let ex = group_into_exchanges(&chat).pop().unwrap();
    assert_eq!(ex.intermediate.len(), 1);
    assert!(ex.intermediate[0].thinking.is_empty());
    assert_eq!(ex.final_msg.unwrap().thinking, "live");
    assert_eq!(chat.messages.last().unwrap().thinking, "old");
    apply_stream_event(&mut chat, Event::AssistantStart);
    tools(&mut chat);
    apply_stream_event(&mut chat, Event::CompactionStart);
    let ex = group_into_exchanges(&chat).pop().unwrap();
    assert_eq!(ex.intermediate.len(), 2);
    assert_eq!(ex.intermediate[0].segments.len(), 106);
    assert_eq!(ex.intermediate[1].segments.len(), 7);
    let meta = ex.meta(true, true, false, Some(318000), None);
    assert!(meta.show_status && meta.keep_open);
    assert_eq!(meta.status_duration, Some(318000));
    assert!(chat.ui.compacting && !chat.ui.live_thinking_active);
    apply_stream_event(&mut chat, Event::CompactionEnd(None));
    assert!(!chat.ui.compacting);
    apply_stream_event(&mut chat, Event::Thinking("next".into()));
    let ex = group_into_exchanges(&chat).pop().unwrap();
    assert_eq!(ex.intermediate[1].thinking, "next");
    assert!(ex.final_msg.unwrap().thinking.is_empty());
}

#[test]
fn compaction_does_not_start_a_turn_or_replace_its_duration() {
    let mut chat = Chat::default();
    apply_stream_event(&mut chat, Event::CompactionStart);
    assert!(chat.ui.turn_started_at.is_none());
    let empty = super::exchange::Exchange::default();
    assert!(!empty.meta(false, true, false, None, None).show_status);
    assert!(!empty.meta(true, true, false, None, None).show_status);
}

#[test]
fn interrupted_text_and_errors_survive_filtering() {
    let mut chat = interrupted();
    chat.messages.last_mut().unwrap().text = "阶段成果".into();
    chat.messages.push(Message {
        role: "assistant".into(),
        stop_reason: Some("error".into()),
        ..Default::default()
    });
    tools(&mut chat);
    let ex = group_into_exchanges(&chat).pop().unwrap();
    assert_eq!(ex.intermediate.len(), 4);
    assert_eq!(ex.intermediate[1].text, "阶段成果");
    assert_eq!(ex.intermediate[2].stop_reason.as_deref(), Some("error"));
}

#[test]
fn resumed_session_preview_after_long_tool_use() {
    use cpui::{Context, Offscreen};
    for (name, dark, reduced) in [
        ("light", false, false),
        ("dark", true, false),
        ("reduced", false, true),
    ] {
        let mut app = fixture(true);
        app.chat.messages = interrupted().messages;
        apply_stream_event(&mut app.chat, Event::AgentStart);
        tools(&mut app.chat);
        let start = Instant::now();
        app.chat.ui.turn_started_at = Some(start - Duration::from_secs(70));
        let mut theme = skin::theme(dark);
        if reduced {
            theme.motion = 0.0;
        }
        let (mut pv, mut ctx) = (Preview(app), Context::new(theme));
        let mut target = Offscreen::new(1000.0, 620.0, 1.0).unwrap();
        for i in 0..12 {
            ctx.input.time = Some(start + Duration::from_millis(i * 40));
            ctx.frame(&mut target, &mut pv);
        }
        let frame = target.snapshot();
        assert_eq!((frame.width, frame.height), (1000, 620));
        if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
            crate::visual::write_preview(
                &std::path::Path::new(&dir).join(format!("resume-{name}.ppm")),
                frame.width,
                frame.height,
                &frame.pixels,
            )
            .unwrap();
        }
    }
}
