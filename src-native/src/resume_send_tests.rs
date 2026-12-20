use crate::{chat::Chat, protocol::Event, worker::Worker};
use serde_json::{Value, json};
use tokio::sync::mpsc::Receiver;

fn cached() -> (Chat, Receiver<Value>) {
    let (worker, inbox) = Worker::recording();
    let chat = Chat {
        cached_open: true,
        history_token: Some("v1".into()),
        session: Some("A".into()),
        loading_history: true,
        worker: Some(worker),
        model: Some(serde_json::from_value(model("m")).unwrap()),
        draft: "发给 A".into(),
        ..Chat::default()
    };
    (chat, inbox)
}

fn model(id: &str) -> Value {
    json!({"provider":"provider","id":id})
}

fn reply(chat: &mut Chat, command: &str, data: Value) {
    chat.handle(Event::Response {
        command: command.into(),
        id: None,
        result: Ok(data),
    });
}

fn state(chat: &mut Chat, path: &str, id: &str) {
    reply(
        chat,
        "get_state",
        json!({"sessionFile":path,"model":model(id)}),
    );
}

fn history(chat: &mut Chat) {
    reply(
        chat,
        "get_native_history",
        json!({"unchanged":true,"revision":"v1"}),
    );
}

fn prompts(inbox: &mut Receiver<Value>) -> Vec<Value> {
    std::iter::from_fn(|| inbox.try_recv().ok())
        .filter(|v| v["type"] == "prompt")
        .collect()
}

#[test]
fn early_submit_waits_for_both_replies_in_either_order_and_sends_once() {
    for history_first in [false, true] {
        let (mut chat, mut inbox) = cached();
        assert!(chat.composer_ready());
        chat.submit();
        assert!(!chat.composer_ready() && chat.has_pending_work());
        chat.submit();
        if history_first {
            history(&mut chat)
        } else {
            state(&mut chat, "A", "m")
        }
        assert!(prompts(&mut inbox).is_empty());
        if history_first {
            state(&mut chat, "A", "m")
        } else {
            history(&mut chat)
        }
        state(&mut chat, "A", "m");
        let sent = prompts(&mut inbox);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["message"], "发给 A");
        assert!(chat.draft.is_empty() && chat.pending_send.is_none());
    }
}

#[test]
fn changed_or_cancelled_submission_keeps_draft() {
    for case in [
        "path", "version", "draft", "model", "stop", "closed", "error", "busy",
    ] {
        let (mut chat, mut inbox) = cached();
        chat.submit();
        match case {
            "draft" => chat.draft.push('!'),
            "stop" => chat.cancel(),
            "closed" => chat.handle(Event::Closed("closed".into())),
            "error" => chat.handle(Event::Response {
                command: "get_native_history".into(),
                id: None,
                result: Err("history unavailable".into()),
            }),
            "busy" => chat.ui.compacting = true,
            _ => {}
        }
        if chat.has_worker() {
            state(
                &mut chat,
                if case == "path" { "B" } else { "A" },
                if case == "model" { "other" } else { "m" },
            );
        }
        if case == "version" {
            reply(
                &mut chat,
                "get_native_history",
                json!({"revision":"v2","messages":[]}),
            );
        } else if chat.has_worker() {
            history(&mut chat);
        }
        assert!(prompts(&mut inbox).is_empty(), "{case}");
        assert!(
            chat.pending_send.is_none() && chat.draft.starts_with("发给 A"),
            "{case}"
        );
    }
}

#[test]
fn no_preview_token_or_worker_no_early_send() {
    let (mut chat, _) = cached();
    chat.history_token = None;
    assert!(!chat.composer_ready());
    chat.history_token = Some("v1".into());
    chat.worker = None;
    assert!(!chat.composer_ready());
}
