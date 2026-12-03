use super::{
    exchange_merge::{merge_tool_rounds, split_tool_rounds},
    exchange_tools::{effective_segments, was_paused},
    rpc::parse_event,
    types::{Message, MessageSegment},
};
use crate::protocol::Event;

fn seg_text(text: &str) -> MessageSegment {
    MessageSegment {
        kind: "text".into(),
        text: text.into(),
        ..Default::default()
    }
}

fn seg_tool(id: &str, name: &str) -> MessageSegment {
    MessageSegment {
        kind: "toolCall".into(),
        id: id.into(),
        name: name.into(),
        ..Default::default()
    }
}

#[test]
fn merge_tool_rounds_ignores_whitespace_only_text_and_splits_cleanly() {
    let r1 = Message {
        role: "assistant".into(),
        text: "先查一下".into(),
        segments: vec![seg_text("先查一下"), seg_tool("t1", "bash"), seg_text("\n")],
        timestamp: Some(1000),
        ..Default::default()
    };
    let r2 = Message {
        role: "assistant".into(),
        text: "   \n".into(),
        segments: vec![seg_text("   \n"), seg_tool("t2", "mcp__computer_use__js")],
        timestamp: Some(2000),
        stop_reason: Some("aborted".into()),
        ..Default::default()
    };
    let merged = merge_tool_rounds(&[r1, r2], false);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].timestamp, Some(1000));
    assert_eq!(merged[0].stop_reason.as_deref(), Some("aborted"));
    let (inter, fin) = split_tool_rounds(Vec::new(), merged.into_iter().next(), false);
    assert_eq!(inter.len(), 1);
    let summary = fin.expect("summary part");
    assert!(summary.text.is_empty());
    assert!(effective_segments(&summary).is_empty());
}

#[test]
fn aborted_message_end_does_not_emit_top_banner_error_and_marks_paused() {
    let line = r#"{"type":"message_end","message":{"role":"assistant","stopReason":"aborted","errorMessage":"Request aborted","content":[]}}"#;
    let event = parse_event(line).expect("assistant end event");
    let Event::AssistantEnd(msg) = event else {
        panic!("message_end must not emit top-level MessageError");
    };
    assert_eq!(msg.stop_reason.as_deref(), Some("aborted"));
    assert!(was_paused(&[msg]));
    let ext = parse_event(r#"{"type":"extension_error","error":"boom"}"#);
    assert!(matches!(ext, Some(Event::MessageError(ref e)) if e == "boom"));
}
