//! Opt-in, Windows-only local benchmark. Emit timings and counts, never text or paths.
#![cfg(windows)]

use std::{
    thread,
    time::{Duration, Instant},
};

use cpui::Waker;
use serde_json::json;

use crate::{
    app::Piazza,
    chat::{Chat, same_path},
    protocol::Event,
    worker::Worker,
};

#[path = "session_switch_fixture.rs"]
mod fixture;

fn wait(chat: &mut Chat, start: Instant) -> (Duration, bool, Option<Duration>, usize) {
    let mut history = None;
    let mut preview = None;
    let mut sample = Vec::new();
    loop {
        assert!(start.elapsed() < Duration::from_secs(120), "timeout");
        assert!(chat.error.is_none(), "benchmark worker failed");
        chat.poll_preview();
        if preview.is_none()
            && let Some(view) = &chat.preview.view
        {
            preview = Some(start.elapsed());
            sample = view.messages.clone();
            assert!(!chat.composer_ready() && chat.messages.is_empty());
        }
        if let Some(event) = chat.worker.as_ref().and_then(Worker::next) {
            if let Event::Response {
                command,
                result: Ok(data),
                ..
            } = &event
                && command == "get_native_history"
            {
                history = Some((start.elapsed(), data["unchanged"] == true));
            }
            chat.handle(event);
        } else {
            thread::park_timeout(Duration::from_millis(5));
        }
        if chat.connected
            && !chat.loading_history
            && chat.switching.is_none()
            && let Some(result) = history
        {
            assert!(chat.error.is_none() && !chat.messages.is_empty());
            assert!(chat.preview.view.is_none());
            let end = &chat.messages[chat.messages.len() - sample.len()..];
            for (a, b) in sample.iter().zip(end) {
                assert!(a.role == b.role && a.timestamp == b.timestamp && a.steered == b.steered);
                if a.role != "toolResult" {
                    assert!(
                        a.text == b.text && a.images == b.images,
                        "preview content mismatch"
                    );
                }
            }
            return (result.0, result.1, preview, sample.len());
        }
    }
}

fn buffer(chat: &Chat) -> (usize, usize, u64) {
    (
        chat.messages.as_ptr() as usize,
        chat.messages.len(),
        chat.ui.history_revision,
    )
}

#[test]
#[ignore = "requires isolated PiazzaRealBench copies and staged Pi worker"]
fn large_session() {
    let (cwd, paths) = fixture::copies();
    let mut app = Piazza::default();
    let current = thread::current();
    let waker = Waker::new(move || current.unpark());
    let mut previous = [None; 2];
    for step in 0..7 {
        let slot = step % 2;
        let label = ["Bench A", "Bench B"][slot];
        let path = &paths[slot];
        let start = Instant::now();
        app.switch_to(cwd.clone(), Some(path.clone()), label.into(), &waker);
        let select = start.elapsed();
        let visible = buffer(&app.chat);
        // Exercise the same submit path before polling the worker. Cancel the
        // local intent synchronously, without sending a prompt to a provider.
        let accepted = if step >= 2 && slot == 0 {
            assert!(app.chat.cached_open && !app.chat.connected);
            let old_model = app.chat.model.take();
            app.chat.model =
                Some(serde_json::from_value(json!({"provider":"test","id":"offline"})).unwrap());
            app.chat.draft = "offline".into();
            app.chat.submit();
            let elapsed = start.elapsed();
            assert!(app.chat.pending_send.is_some());
            app.chat.cancel();
            app.chat.draft.clear();
            app.chat.model = old_model;
            Some(elapsed)
        } else {
            None
        };
        let (history, unchanged, preview, count) = wait(&mut app.chat, start);
        if step == 0 {
            assert!(preview.is_some() && count > 0);
        }
        if step >= 2 {
            assert!(preview.is_none());
        }
        let ready = start.elapsed();
        assert!(same_path(app.chat.session_file.as_deref().unwrap(), path));
        let loaded = buffer(&app.chat);
        let reused = previous[slot] == Some(visible) && loaded == visible;
        let milliseconds = |t: Duration| t.as_secs_f64() * 1000.0;
        eprintln!(
            "{}",
            json!({
                "session":label, "visit":step / 2 + 1, "select_ms":milliseconds(select),
                "history_ms":milliseconds(history), "ready_ms":milliseconds(ready),
                "accepted_ms":accepted.map(milliseconds),
                "preview_ms":preview.map(milliseconds), "preview_count":count,
                "visible":visible.1, "messages":loaded.1, "reused":reused, "unchanged":unchanged,
            })
        );
        previous[slot] = Some(loaded);
    }
}
