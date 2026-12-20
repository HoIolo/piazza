use std::{
    fs,
    io::Write,
    ops::Range,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;

use super::{COUNT, ready, select};
use crate::{app::Piazza, chat::Chat, history_images};

const TIME: &str = "2026-12-19T00:00:00.000Z";
const BUDGET: usize = 8 * 1024 * 1024;

pub(super) fn create(root: &Path, sessions: &Path, id: &str) -> PathBuf {
    let header = json!({"type":"session", "id":id, "version":3, "cwd":root, "timestamp":TIME});
    let file = sessions.join(format!("{id}.jsonl"));
    fs::write(&file, format!("{header}\n")).unwrap();
    file
}

pub(super) fn append(path: &Path, id: &str, indices: Range<usize>, image: Option<&str>) {
    let mut file = fs::OpenOptions::new().append(true).open(path).unwrap();
    for n in indices {
        let text = format!("{id}-{n}");
        let content = match image {
            None => json!(text),
            Some(data) => json!([
                {"type":"text", "text":text},
                {"type":"image", "data":data, "mimeType":"image/png"}
            ]),
        };
        let entry = json!({
            "type":"message", "id":format!("{n:08x}"), "timestamp":TIME,
            "parentId":n.checked_sub(1).map(|i| format!("{i:08x}")),
            "message":{"role":"user", "content":content, "timestamp":1797638400000_u64}
        });
        writeln!(file, "{entry}").unwrap();
    }
}

pub(super) fn image_switch(root: &Path, sessions: &Path) {
    let icons = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src-tauri/icons");
    let mut images = ["128x128@2x.png", "icon.png", "source.png"]
        .map(|name| STANDARD.encode(fs::read(icons.join(name)).unwrap()));
    images.sort_by_key(String::len);
    let [recent, first, second] = images;
    // Pack the budget with newer PNGs. Neither older PNG can fit the remainder.
    let count = 2 + BUDGET / recent.len();
    assert!(count > 2 && first != second);
    let file = create(root, sessions, "C");
    append(&file, "C", 0..1, Some(&first));
    append(&file, "C", 1..2, Some(&second));
    append(&file, "C", 2..count, Some(&recent));
    let cwd = root.to_str().unwrap();
    let mut app = Piazza::default();
    // Redirect the worker while the initial history request is still in flight.
    let other = sessions.join("B.jsonl");
    select(&mut app, cwd, &other);
    select(&mut app, cwd, &file);
    ready(&mut app, &file, count);
    check_projection(&app.chat, &recent);
    let revision = app.chat.ui.history_revision;
    let token = app.chat.history_token.clone().unwrap();
    let buffer = app.chat.messages.as_ptr();
    fetch(&mut app.chat, 0, &first, true);

    select(&mut app, cwd, &other);
    ready(&mut app, &other, COUNT);
    select(&mut app, cwd, &file);
    assert_eq!(app.chat.messages.as_ptr(), buffer);
    ready(&mut app, &file, count);
    assert_eq!(app.chat.messages.as_ptr(), buffer);
    assert_eq!(app.chat.ui.history_revision, revision);
    assert_eq!(app.chat.history_token.as_ref(), Some(&token));
    check_projection(&app.chat, &recent);
    // The second reference has never been fetched, so an unchanged history
    // response must still have populated the new session manager's image index.
    fetch(&mut app.chat, 1, &second, true);
    fetch(&mut app.chat, 0, &first, false);
}

fn check_projection(chat: &Chat, recent: &str) {
    let mut inline = 0;
    for (i, message) in chat.messages.iter().enumerate() {
        assert_eq!(message.images.len(), 1);
        let image = &message.images[0];
        if i < 2 {
            assert!(image.data.is_empty() && image.history_ref.is_some());
        } else {
            assert!(image.history_ref.is_none() && image.data.as_str() == recent);
        }
        inline += image.data.len();
    }
    assert!(inline <= BUDGET && inline + recent.len() > BUDGET);
    eprintln!("images: {inline} inline bytes, 2 deferred");
}

fn fetch(chat: &mut Chat, index: usize, expected: &str, uncached: bool) {
    let start = Instant::now();
    let mut initial = true;
    loop {
        history_images::begin(chat);
        let data = history_images::resolve(&chat.messages[index].images[0]);
        history_images::end(chat);
        if initial && uncached {
            assert!(data.is_empty(), "unexpected cache hit for image {index}");
        }
        if !data.is_empty() {
            assert!(data.as_str() == expected, "wrong image {index}");
            eprintln!(
                "image {index}: {} bytes in {:?}",
                data.len(),
                start.elapsed()
            );
            return;
        }
        initial = false;
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "image {index} timeout"
        );
        std::thread::sleep(Duration::from_millis(2));
        chat.poll();
        assert!(chat.error.is_none(), "{:?}", chat.error);
    }
}
