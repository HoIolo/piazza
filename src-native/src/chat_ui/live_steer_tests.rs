use crate::{
    chat::{Chat, same_path},
    chat_ui::{
        exchange::group_into_exchanges,
        live_steer::PendingSteer,
        types::{Message, MessageSegment},
    },
    protocol::{self, Event},
};

fn busy_chat(prompt: &str) -> Chat {
    let mut chat = Chat::default();
    chat.connected = true;
    chat.session_file = Some(r"C:\Users\admin\.pi\agent\sessions\s1.jsonl".into());
    chat.prompt = Some(prompt.into());
    chat.generating = true;
    chat.ui.start_turn();
    chat
}

#[test]
fn first_user_message_end_triggers_sidebar_refresh_without_duplicating_prompt() {
    let mut chat = busy_chat("安装游戏和 mod");
    let ev = protocol::parse(
        r#"{"type":"message_end","message":{"role":"user","content":"安装游戏和 mod","timestamp":1000}}"#,
    )
    .expect("user message_end parsed");
    chat.handle(ev);

    assert!(chat.session_persisted);
    assert!(chat.refreshing_projects);
    let exchanges = group_into_exchanges(&chat);
    assert_eq!(exchanges.len(), 1);
    assert_eq!(exchanges[0].user.as_ref().unwrap().text, "安装游戏和 mod");
    assert!(exchanges[0].trailing_steers.is_empty());
}

#[test]
fn session_info_changed_updates_name_and_refreshes_sidebar() {
    let mut chat = busy_chat("初始提问");
    let ev = protocol::parse(r#"{"type":"session_info_changed","name":"游戏与 Mod 安装"}"#)
        .expect("session_info_changed parsed");
    chat.handle(ev);

    assert_eq!(chat.session_name.as_deref(), Some("游戏与 Mod 安装"));
    assert!(chat.session_persisted);
    assert!(chat.refreshing_projects);
}

#[test]
fn optimistic_steer_renders_immediately_and_reconciles_on_user_end() {
    let mut chat = busy_chat("初始提问");
    chat.ui.prompt_confirmed = true;
    chat.ui.pending_steers.push(PendingSteer {
        id: "steer:1".into(),
        message: Message {
            role: "user".into(),
            text: "先别覆盖存档".into(),
            steered: true,
            timestamp: Some(1200),
            ..Message::default()
        },
    });

    let before = group_into_exchanges(&chat);
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].trailing_steers.len(), 1);
    assert_eq!(before[0].trailing_steers[0].text, "先别覆盖存档");

    chat.handle(Event::AssistantEnd(Message {
        role: "assistant".into(),
        segments: vec![MessageSegment {
            kind: "toolCall".into(),
            id: "t1".into(),
            name: "bash".into(),
            ..Default::default()
        }],
        timestamp: Some(1100),
        ..Message::default()
    }));
    let steer_ev = protocol::parse(
        r#"{"type":"message_end","message":{"role":"user","content":[{"type":"text","text":"先别覆盖存档"}],"timestamp":1250}}"#,
    )
    .expect("steer user message_end parsed");
    chat.handle(steer_ev);

    assert!(chat.ui.pending_steers.is_empty());
    let mid = group_into_exchanges(&chat);
    assert_eq!(mid.len(), 1);
    assert_eq!(mid[0].trailing_steers.len(), 1);
    assert_eq!(mid[0].trailing_steers[0].text, "先别覆盖存档");

    chat.handle(Event::AssistantEnd(Message {
        role: "assistant".into(),
        text: "好的，已跳过存档目录。".into(),
        timestamp: Some(1500),
        ..Message::default()
    }));
    let after = group_into_exchanges(&chat);
    assert_eq!(after.len(), 1);
    assert!(after[0].trailing_steers.is_empty());
    assert_eq!(after[0].others.len(), 1);
    assert_eq!(after[0].others[0].text, "先别覆盖存档");
}

#[test]
fn failed_steer_response_removes_optimistic_bubble_and_restores_draft() {
    let mut chat = busy_chat("初始提问");
    chat.ui.pending_steers.push(PendingSteer {
        id: "steer:1".into(),
        message: Message {
            role: "user".into(),
            text: "先备份一下".into(),
            steered: true,
            ..Message::default()
        },
    });
    chat.handle(Event::Response {
        id: Some("steer:1".into()),
        command: "steer".into(),
        result: Err("steer failed".into()),
    });

    assert!(chat.ui.pending_steers.is_empty());
    assert_eq!(chat.draft, "先备份一下");
    assert_eq!(chat.error.as_deref(), Some("steer failed"));
}

#[test]
fn queue_update_and_follow_up_start_new_exchange_when_delivered() {
    let mut chat = busy_chat("第一轮问题");
    chat.ui.prompt_confirmed = true;
    let q = protocol::parse(r#"{"type":"queue_update","steering":[],"followUp":["顺便验证完整性"]}"#)
        .expect("queue_update parsed");
    chat.handle(q);
    assert_eq!(chat.ui.follow_up_queue, vec!["顺便验证完整性"]);

    chat.handle(Event::AssistantEnd(Message {
        role: "assistant".into(),
        text: "第一轮完成".into(),
        timestamp: Some(1300),
        ..Message::default()
    }));
    let fu = protocol::parse(
        r#"{"type":"message_end","message":{"role":"user","content":"顺便验证完整性","timestamp":1400}}"#,
    )
    .expect("follow_up user message_end parsed");
    chat.handle(fu);

    let exchanges = group_into_exchanges(&chat);
    assert_eq!(exchanges.len(), 2);
    assert_eq!(exchanges[1].user.as_ref().unwrap().text, "顺便验证完整性");
}

#[cfg(windows)]
#[test]
fn windows_path_matching_handles_case_and_separators() {
    assert!(same_path(
        r"C:\Users\admin\Desktop",
        r"\\?\c:/Users/admin/Desktop"
    ));
}
