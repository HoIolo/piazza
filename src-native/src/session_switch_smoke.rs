//! Real worker, synthetic history only. No prompt is submitted.
use std::time::{Duration, Instant};
use std::{fs, path::Path};

use cpui::{App, Context, Offscreen, Ui, Waker};

use crate::{app::Piazza, chat::same_path, data_dir, skin, timeline};

#[path = "session_switch_images.rs"]
mod fixtures;

const COUNT: usize = 80;
const CHILD: &str = "PIAZZA_SWITCH_SMOKE_CHILD";

#[test]
#[ignore = "requires staged Pi runtime with native history validation"]
fn warm_switch() {
    // Isolate inherited worker configuration without mutating the test runner's environment.
    if std::env::var_os(CHILD).is_none() {
        let tmp = tempfile::TempDir::with_prefix("PiazzaSwitch-").unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "session_switch_smoke::warm_switch"])
            .args(["--ignored", "--nocapture"])
            .env(CHILD, tmp.path())
            .env("PIAZZA_DATA_DIR", tmp.path())
            .env("PIAZZA_MEMORY_ENABLED", "0")
            .status()
            .unwrap();
        assert!(status.success());
        assert!(tmp.path().join("passed").exists(), "child test did not run");
        return;
    }
    let root = data_dir::data_root().unwrap();
    assert_eq!(root.as_os_str(), std::env::var_os(CHILD).unwrap());
    assert_eq!(root.parent(), Some(std::env::temp_dir().as_path()));
    let name = root.file_name().unwrap().to_string_lossy();
    assert!(name.starts_with("PiazzaSwitch-"));
    assert!(root.read_dir().unwrap().next().is_none());
    let sessions = data_dir::sessions_dir().unwrap();
    fs::create_dir_all(&sessions).unwrap();
    for id in ["A", "B"] {
        let file = fixtures::create(&root, &sessions, id);
        fixtures::append(&file, id, 0..COUNT, None);
    }
    exercise(root.to_str().unwrap(), &sessions);
    fixtures::image_switch(&root, &sessions);
    fs::write(root.join("passed"), []).unwrap();
}

struct Stage(Piazza);

impl App for Stage {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        timeline::ui_in_stage(&mut self.0.chat, ui, 760.0, 960.0);
    }
}

fn exercise(cwd: &str, sessions: &Path) {
    let [a, b] = ["A.jsonl", "B.jsonl"].map(|file| sessions.join(file));
    let mut stage = Stage(Piazza::default());
    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(960.0, 620.0, 1.0).unwrap();
    select(&mut stage.0, cwd, &a);
    ready(&mut stage.0, &a, COUNT);
    ctx.frame(&mut target, &mut stage);
    ctx.input.pointer = Some((500.0, 300.0));
    ctx.input.scroll = -300.0;
    ctx.frame(&mut target, &mut stage);
    ctx.frame(&mut target, &mut stage);
    assert!(stage.0.chat.ui.history.reading_position().is_some());
    let app = &mut stage.0;
    app.chat.draft = "草稿 A".into();
    app.chat.ui.expanded_exchanges.insert(0);
    let revision = app.chat.ui.history_revision;
    let token = app.chat.history_token.clone().unwrap();
    let buffer = app.chat.messages.as_ptr();
    let check_a = |app: &Piazza| {
        assert_eq!(app.chat.messages.len(), COUNT);
        assert_eq!(app.chat.messages.as_ptr(), buffer);
        assert_eq!(app.chat.ui.history_revision, revision);
        assert_eq!(app.chat.history_token.as_ref(), Some(&token));
        assert!(app.chat.timeline_content.is_some());
        assert!(app.chat.ui.expanded_exchanges.contains(&0));
        assert_eq!(app.chat.draft, "草稿 A");
    };
    select(app, cwd, &b);
    ready(app, &b, COUNT);
    assert!(app.chat.draft.is_empty() && app.chat.ui.expanded_exchanges.is_empty());
    ctx.frame(&mut target, &mut stage);
    let pixels_b = target.snapshot().pixels.clone();
    assert!(stage.0.chat.ui.history.reading_position().is_none());
    let start = Instant::now();
    select(&mut stage.0, cwd, &a);
    check_a(&stage.0);
    let draw = Instant::now();
    ctx.frame(&mut target, &mut stage);
    let render = draw.elapsed();
    eprintln!("warm A: {:?} incl. {render:?} draw", start.elapsed());
    assert!(stage.0.chat.ui.history.reading_position().is_some());
    assert!(target.snapshot().pixels != pixels_b);
    let app = &mut stage.0;
    ready(app, &a, COUNT);
    check_a(app);
    for pairs in [1, 2] {
        for _ in 0..pairs {
            select(app, cwd, &b);
            assert_eq!(app.chat.messages.len(), COUNT);
            select(app, cwd, &a);
            check_a(app);
        }
        ready(app, &a, COUNT);
        check_a(app);
    }
    select(app, cwd, &b);
    ready(app, &b, COUNT);
    fixtures::append(&a, "A", COUNT..COUNT + 1, None);
    select(app, cwd, &a);
    ready(app, &a, COUNT + 1);
    assert_ne!(app.chat.history_token.as_ref(), Some(&token));
    assert_eq!(app.chat.draft, "草稿 A");
}

fn select(app: &mut Piazza, cwd: &str, file: &Path) {
    let id = file.file_stem().unwrap().to_str().unwrap();
    let path = file.to_str().unwrap().to_owned();
    let start = Instant::now();
    app.switch_to(cwd.into(), Some(path), id.into(), &Waker::new(|| {}));
    let visible = app.chat.messages.len();
    eprintln!("select {id}: {:?}, {visible} visible", start.elapsed());
    check_messages(app, id);
}

fn check_messages(app: &Piazza, id: &str) {
    for (index, message) in app.chat.messages.iter().enumerate() {
        assert_eq!(message.text, format!("{id}-{index}"));
    }
}

fn ready(app: &mut Piazza, file: &Path, count: usize) {
    let id = file.file_stem().unwrap().to_str().unwrap();
    let start = Instant::now();
    loop {
        app.chat.poll();
        app.bg_chats.poll();
        check_messages(app, id);
        let chat = &app.chat;
        assert!(chat.error.is_none(), "{:?}", chat.error);
        if chat.connected && !chat.loading_history && chat.switching.is_none() {
            let path = chat.session_file.as_deref().unwrap();
            assert!(same_path(path, file.to_str().unwrap()));
            assert_eq!(chat.messages.len(), count);
            eprintln!("ready {id}: {:?}, {count} messages", start.elapsed());
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(30), "timeout {id}");
        std::thread::sleep(Duration::from_millis(2));
    }
}
