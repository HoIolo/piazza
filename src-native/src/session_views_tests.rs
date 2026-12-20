use serde_json::{Value, json};

use super::*;
use crate::{chat_pool::BackgroundPool, protocol::Event};

fn saved(path: &str) -> Chat {
    let mut chat = Chat {
        cwd: "here".into(),
        session_file: Some(path.into()),
        session_persisted: true,
        ..Chat::default()
    };
    reply(
        &mut chat,
        "get_native_history",
        json!({
            "messages": [{ "role": "user", "text": path }], "revision": "v1"
        }),
    );
    chat
}

fn reply(chat: &mut Chat, command: &str, data: Value) {
    chat.handle(Event::Response {
        command: command.into(),
        id: None,
        result: Ok(data),
    });
}

#[test]
fn bounded_cache_separates_workspaces_and_uses_the_current_branch() {
    let mut views = RecentViews::default();
    for i in 0..=KEEP {
        views.save(&mut saved(&i.to_string()));
    }
    assert!(views.take("here", Some("0")).is_none());
    assert!(views.take("elsewhere", Some("1")).is_none());
    assert!(views.take("here", None).is_none());
    assert!(views.take("here", Some("1")).is_some());
    let mut fork = saved("fork");
    fork.session = Some("previous".into());
    assert!(!fork.matches("here", Some("previous")));
    views.save(&mut fork);
    assert!(views.take("here", Some("previous")).is_none());
    assert!(views.take("here", Some("fork")).is_some());
}

#[test]
fn budget_evicts_oldest_and_keeps_draft_without_stale_token() {
    let mut views = RecentViews::default();
    for path in ["a", "b"] {
        let mut chat = saved(path);
        chat.history_bytes = BUDGET / 2 + 1;
        views.save(&mut chat);
    }
    assert!(views.take("here", Some("a")).is_none());
    assert!(views.take("here", Some("b")).is_some());
    let mut huge = saved("big");
    huge.history_bytes = BUDGET + 1;
    huge.draft = "keep me".into();
    views.save(&mut huge);
    let view = views.take("here", Some("big")).unwrap();
    assert!(view.messages.is_empty() && view.revision.is_none());
    assert_eq!(view.draft, "keep me");
}

#[test]
fn retired_background_sessions_are_cached_until_deleted() {
    let mut pool = BackgroundPool::default();
    pool.push(saved("finished"));
    pool.push(saved("deleted"));
    assert!(pool.poll());
    assert_eq!(pool.len(), 0);
    pool.stop_matching("deleted");
    assert!(pool.views.take("here", Some("deleted")).is_none());
    assert!(pool.views.take("here", Some("finished")).is_some());
}

#[test]
fn late_responses_and_cancelled_switch_cannot_unlock_wrong_chat() {
    let mut chat = saved("target");
    chat.switching = Some(crate::chat_sync::Switch::Requested);
    chat.loading_history = true;
    reply(&mut chat, "get_state", json!({"sessionFile":"old"}));
    reply(&mut chat, "get_native_history", json!({"messages":[]}));
    assert!(!chat.connected && chat.loading_history);
    assert_eq!(chat.messages[0].text, "target");
    reply(&mut chat, "switch_session", json!({"cancelled":true}));
    assert!(!chat.connected && !chat.loading_history && chat.switching.is_none());
    assert!(chat.error.is_some());
    let mut other = Chat {
        session: Some("target".into()),
        ..Default::default()
    };
    reply(&mut other, "get_state", json!({"sessionFile":"wrong"}));
    assert!(!other.connected && other.error.is_some());
}

#[test]
fn history_validation_keeps_buffers_and_falls_back_for_legacy_workers() {
    let mut chat = saved("one");
    let buffer = chat.messages.as_ptr();
    chat.loading_history = true;
    let revision = chat.ui.history_revision;
    reply(
        &mut chat,
        "get_native_history",
        json!({"unchanged":true,"revision":"v1"}),
    );
    assert!(!chat.loading_history);
    assert_eq!(chat.ui.history_revision, revision);
    assert_eq!(chat.messages.as_ptr(), buffer);
    reply(
        &mut chat,
        "get_native_history",
        json!({"messages":[{"text":"updated"}]}),
    );
    assert!(chat.history_token.is_none());
    assert_eq!(chat.messages[0].text, "updated");
    assert_ne!(chat.ui.history_revision, revision);
}

#[test]
fn stale_pause_clears_on_refresh_and_failed_refresh_stays_read_only() {
    let mut chat = saved("one");
    chat.ui.paused = true;
    reply(
        &mut chat,
        "get_native_history",
        json!({
            "messages":[{"role":"assistant", "text":"done","stopReason":"stop"}]
        }),
    );
    assert!(!chat.ui.paused);
    chat.connected = true;
    chat.loading_history = true;
    chat.handle(Event::Response {
        command: "get_native_history".into(),
        id: None,
        result: Err("bad response".into()),
    });
    assert!(!chat.connected && !chat.loading_history);
    assert_eq!(chat.messages[0].text, "done");
}
