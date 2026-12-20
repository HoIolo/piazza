use super::{
    exchange::history,
    phase::MessagePhase::{Commentary, FinalAnswer, PartialAnswer, Unspecified},
    rpc::parse_event,
    types::Message,
};
use crate::protocol::Event;
use serde_json::json;

fn end(blocks: serde_json::Value, stop: &str) -> Message {
    let frame = json!({"type":"message_end","message":{"role":"assistant","content":blocks,"stopReason":stop}});
    let Some(Event::AssistantEnd(msg)) = parse_event(&frame.to_string()) else {
        panic!()
    };
    msg
}

#[test]
fn live_and_restored_responses_split_progress_from_final_even_without_a_tool() {
    let sig = r#"{"v":1,"id":"msg_1","phase":"commentary"}"#;
    let live = end(
        json!([
            {"type":"text","textSignature":sig,"text":"已确认原因"},
            {"type":"text","phase":"partial_answer","text":"修复已完成"},
            {"type":"text","phase":"final_answer","text":"测试通过"}
        ]),
        "stop",
    );
    let saved: Message =
        serde_json::from_value(json!({"role":"assistant","stopReason":"stop","segments":[
            {"kind":"text","textSignature":sig,"text":"已确认原因"},
            {"kind":"text","phase":"partial_answer","text":"修复已完成"},
            {"kind":"text","phase":"final_answer","text":"测试通过"}
        ]}))
        .unwrap();
    for msg in [live, saved] {
        let ex = history(&[msg]).pop().unwrap();
        let progress = &ex.intermediate[0].segments;
        assert_eq!(progress.len(), 2);
        assert_eq!(progress[0].phase, Commentary);
        assert_eq!(progress[1].phase, PartialAnswer);
        let final_msg = ex.final_msg.unwrap();
        assert_eq!(final_msg.text, "测试通过");
        assert_eq!(final_msg.segments[0].phase, FinalAnswer);
    }
}

#[test]
fn lone_commentary_stays_visible_without_an_empty_final_answer() {
    let msg = end(
        json!([{"type":"text","phase":"commentary","text":"正在复查"}]),
        "toolUse",
    );
    let ex = history(&[msg]).pop().unwrap();
    assert!(ex.final_msg.is_none());
    assert_eq!(ex.intermediate[0].text, "正在复查");
    assert!(ex.meta(false, false, false, None, None).keep_open);
}

#[test]
fn infer_unmarked_tool_updates_without_changing_source_messages() {
    let progress = end(
        json!([
            {"type":"text","text":"已定位问题"},
            {"type":"toolCall","name":"bash","id":"cmd","arguments":{}},
            {"type":"text","text":"正在复查"}
        ]),
        "toolUse",
    );
    let answer = end(
        json!([{"type":"text","text":"检查通过","textSignature":"{invalid"}]),
        "stop",
    );
    let original = [progress, answer];
    let ex = history(&original).pop().unwrap();
    assert_eq!(original[0].segments[0].phase, Unspecified);
    let segments = &ex.intermediate[0].segments;
    assert_eq!(segments[0].phase, Commentary);
    assert_eq!(segments[1].kind, "toolCall");
    assert_eq!(segments[2].phase, Commentary);
    assert_eq!(ex.final_msg.unwrap().segments[0].phase, FinalAnswer);
}
