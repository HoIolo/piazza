use super::*;
use crate::{chat_ui::phase::MessagePhase, protocol::Event, worker::Worker};
use serde_json::json;
use std::{io::Write, time::Duration};

fn file() -> tempfile::NamedTempFile {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    writeln!(f, "{}", json!({"type":"session","version":3,"cwd":"here"})).unwrap();
    f
}

fn row(f: &mut tempfile::NamedTempFile, id: &str, parent: Option<&str>, role: &str, body: &str) {
    writeln!(
        f,
        "{}",
        json!({"type":"message","id":id,"parentId":parent,
        "message":{"role":role,"content":body}})
    )
    .unwrap();
}

#[test]
fn follows_leaf_through_metadata_and_skips_an_abandoned_fork() {
    let mut f = file();
    row(&mut f, "a", None, "user", "Q");
    row(&mut f, "b", Some("a"), "assistant", "discarded");
    row(&mut f, "c", Some("a"), "assistant", "answer");
    writeln!(
        f,
        "{}",
        json!({"type":"session_info","id":"d","parentId":"c"})
    )
    .unwrap();
    let m = tail::read_file(f.path(), "here").unwrap();
    assert_eq!(m.len(), 2);
    assert_eq!(m[1].text, "answer");
    assert!(tail::read_file(f.path(), "another").is_none());
    write!(f, "{{").unwrap();
    assert!(tail::read_file(f.path(), "here").is_none());
}

#[test]
fn skips_partial_large_lines_and_keeps_recent_turns_and_steers() {
    let mut f = file();
    row(&mut f, "a", None, "user", &"图".repeat(750000));
    row(&mut f, "b", Some("a"), "assistant", "previous");
    row(&mut f, "c", Some("b"), "user", "question");
    row(&mut f, "d", Some("c"), "toolResult", "result");
    row(&mut f, "e", Some("d"), "user", "steer");
    row(&mut f, "f", Some("e"), "assistant", "answer");
    let m = tail::read_file(f.path(), "here").unwrap();
    assert_eq!(m.len(), 4);
    assert!(m[2].steered);
    assert_eq!(m.last().unwrap().text, "answer");
}

#[test]
fn projects_phases_images_and_tool_calls_without_replaying_hidden_fields() {
    let m = project::message(
        &json!({"role":"assistant","content":[
            {"type":"thinking","thinking":"private"},
            {"type":"text","text":"progress","phase":"commentary"},
            {"type":"image","data":"AQID","mimeType":"image/png","historyRef":"not-trusted"},
            {"type":"toolCall","id":"call","name":"bash","arguments":{"command":"echo hi"}}
        ]}),
        "a",
    )
    .unwrap();
    assert_eq!(m.text, "progress");
    assert_eq!(m.segments[0].phase, MessagePhase::Commentary);
    assert_eq!(m.segments[1].summary, "echo hi");
    assert_eq!(m.images.len(), 1);
    assert!(m.thinking.is_empty() && m.images[0].history_ref.is_none());
}

fn loading() -> Chat {
    let (worker, _) = Worker::recording();
    let mut chat = Chat {
        worker: Some(worker),
        loading_history: true,
        session: Some("a".into()),
        ..Default::default()
    };
    let (tx, rx) = std::sync::mpsc::channel();
    chat.preview.job = Some(Job::run(
        Waker::new(move || {
            let _ = tx.send(());
        }),
        || {
            Ok(Some(vec![Message {
                role: "user".into(),
                text: "preview".into(),
                ..Default::default()
            }]))
        },
    ));
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    chat
}

#[test]
fn late_preview_cannot_replace_the_authoritative_history_or_another_session() {
    for early in [false, true] {
        let mut chat = loading();
        if early {
            chat.poll_preview();
            assert!(chat.preview.view.is_some());
            assert!(chat.messages.is_empty() && !chat.composer_ready());
        }
        chat.handle(Event::Response {
            id: None,
            command: "get_native_history".into(),
            result: Ok(json!({"messages":[{"role":"user","text":"correct"}],"revision":"v1"})),
        });
        chat.poll_preview();
        assert!(chat.preview.view.is_none());
        assert_eq!(chat.messages[0].text, "correct");
    }
    let mut chat = loading();
    chat.handle(Event::Closed("closed".into()));
    chat.poll_preview();
    assert!(chat.preview.view.is_none() && chat.messages.is_empty());
}

#[test]
fn cache_and_unsent_draft_do_not_inherit_temporary_rows() {
    let mut chat = loading();
    chat.session_persisted = true;
    chat.draft = "draft".into();
    chat.poll_preview();
    let mut views = crate::session_views::RecentViews::default();
    views.save(&mut chat);
    let mut restored = Chat::default();
    views.take("", Some("a")).unwrap().restore(&mut restored);
    assert!(restored.messages.is_empty() && restored.history_token.is_none());
    assert_eq!(restored.draft, "draft");
}
