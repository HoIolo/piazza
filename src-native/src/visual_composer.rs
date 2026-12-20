use std::{
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use cpui::{Context, Key, Offscreen};

use crate::{
    mention_search::search_shallow_bfs,
    protocol::PiCommand,
    skin,
    visual::{Preview, write_preview},
    visual_fixture::fixture,
};

fn click(ctx: &mut Context, target: &mut Offscreen, app: &mut Preview, pos: (f32, f32)) {
    ctx.input.pointer = Some(pos);
    ctx.frame(target, app);
    (ctx.input.pressed, ctx.input.down) = (true, true);
    ctx.frame(target, app);
    (ctx.input.pressed, ctx.input.down, ctx.input.released) = (false, false, true);
    ctx.frame(target, app);
    ctx.input.released = false;
}

fn settle(ctx: &mut Context, target: &mut Offscreen, app: &mut Preview, frames: usize) {
    for _ in 0..frames {
        sleep(Duration::from_millis(16));
        ctx.frame(target, app);
    }
}

fn press_key(ctx: &mut Context, target: &mut Offscreen, app: &mut Preview, key: Key) {
    ctx.input.keys.push(key);
    ctx.frame(target, app);
    ctx.input.keys.clear();
}

fn make_sample_dir(prefix: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new().prefix(prefix).tempdir().unwrap();
    for i in 0..12 {
        std::fs::write(dir.path().join(format!("document_{i:02}.md")), "sample").unwrap();
    }
    dir
}

fn snap_to(dir: &Path, name: &str, target: &Offscreen) {
    let f = target.snapshot();
    write_preview(&dir.join(name), f.width, f.height, &f.pixels).unwrap();
}

fn cmd(name: &str, desc: &str) -> PiCommand {
    PiCommand {
        name: name.into(),
        description: desc.into(),
    }
}

pub fn capture_composer_views(dir: &Path) {
    capture_dark_model_picker_500k(Some(dir));
    capture_dark_slash_menu(Some(dir));
    let tmp = make_sample_dir("piazza-mention-preview");
    let mut base = fixture(false);
    (base.project_trust, base.cwd) = ("always".into(), tmp.path().to_string_lossy().into_owned());
    base.chat.cwd = base.cwd.clone();
    base.chat.commands = vec![cmd("review", "审查当前工作区代码改动")];
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(true)));
    let mut target = Offscreen::new(1280.0, 800.0, 1.5).unwrap();
    settle(&mut ctx, &mut target, &mut app, 3);
    click(&mut ctx, &mut target, &mut app, (417.0, 748.0));
    settle(&mut ctx, &mut target, &mut app, 18);
    snap_to(dir, "dark-mention-panel.ppm", &target);
}

fn capture_dark_model_picker_500k(dir: Option<&Path>) {
    let mut base = fixture(false);
    base.project_trust = "always".into();
    if let Some(m) = &mut base.chat.model {
        m.context_window = 500_000;
    }
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(true)));
    let mut target = Offscreen::new(1280.0, 800.0, 1.5).unwrap();
    settle(&mut ctx, &mut target, &mut app, 3);
    click(&mut ctx, &mut target, &mut app, (1055.0, 748.0));
    settle(&mut ctx, &mut target, &mut app, 18);
    let f = target.snapshot();
    let lum = |x: usize, y: usize| ((f.pixels[y * f.width as usize + x] >> 16) & 0xff) as u8;
    let pill_ys: Vec<_> = (980..1080)
        .filter(|&y| (55..=90).contains(&lum(1470, y)))
        .collect();
    assert!(pill_ys.len() >= 25);
    let (y_top, y_bot) = (pill_ys[3], pill_ys[pill_ys.len() - 4]);
    let mid = lum(1470, y_top);
    for (cx, cy) in [(1425, y_top), (1515, y_top), (1425, y_bot), (1515, y_bot)] {
        assert!(lum(cx, cy).abs_diff(mid) <= 8);
    }
    if let Some(dir) = dir {
        snap_to(dir, "dark-model-picker-500k.ppm", &target);
    }
}

fn capture_dark_slash_menu(dir: Option<&Path>) {
    let mut base = fixture(false);
    (base.project_trust, base.chat.draft) = ("always".into(), "/".into());
    base.chat.commands = vec![
        cmd("subagents-watchdog", "Show or toggle subagent watchdog"),
        cmd("subagents-doctor", "Show subagent diagnostics"),
        cmd("review", "审查当前工作区代码改动"),
    ];
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(true)));
    let mut target = Offscreen::new(1280.0, 800.0, 1.5).unwrap();
    settle(&mut ctx, &mut target, &mut app, 18);
    let f = target.snapshot();
    let lum = |x: usize, y: usize| ((f.pixels[y * f.width as usize + x] >> 16) & 0xff) as u8;
    let active_rows = (700..1020).filter(|&y| lum(1500, y) >= 44).count();
    assert!(
        active_rows >= 36,
        "SlashMenu Row 0 active bg missing: {active_rows}"
    );
    if let Some(dir) = dir {
        snap_to(dir, "dark-slash-menu.ppm", &target);
    }
    press_key(&mut ctx, &mut target, &mut app, Key::Down);
    assert_eq!(app.0.chat.slash_index, 1);
    press_key(&mut ctx, &mut target, &mut app, Key::Enter);
    assert_eq!(app.0.chat.draft, "/subagents-doctor ");
}

#[test]
fn dark_slash_and_context_pill_render_and_interact_cleanly() {
    capture_dark_slash_menu(None);
    capture_dark_model_picker_500k(None);
}

#[test]
fn plus_mention_panel_is_async_floating_full_height_and_keeps_composer_stationary() {
    let dir = make_sample_dir("piazza-mention-test");
    assert_eq!(search_shallow_bfs(dir.path().to_str().unwrap(), 8).len(), 8);
    let mut base = fixture(false);
    base.cwd = dir.path().to_string_lossy().into_owned();
    base.chat.cwd = base.cwd.clone();
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(true)));
    let mut target = Offscreen::new(1280.0, 800.0, 1.0).unwrap();
    settle(&mut ctx, &mut target, &mut app, 3);
    let before = target.snapshot().pixels.clone();
    let t0 = Instant::now();
    click(&mut ctx, &mut target, &mut app, (417.0, 748.0));
    assert!(app.0.chat.attach_open && t0.elapsed() < Duration::from_millis(80));
    settle(&mut ctx, &mut target, &mut app, 18);
    assert_eq!(app.0.chat.mention_search.hits().len(), 8);
    let after = target.snapshot();
    assert_ne!(&before[640450..640900], &after.pixels[640450..640900]);
    assert_eq!(&before[947650..948200], &after.pixels[947650..948200]);
    click(&mut ctx, &mut target, &mut app, (320.0, 200.0));
    ctx.frame(&mut target, &mut app);
    assert!(!app.0.chat.attach_open);
}

#[test]
fn digits_after_cjk_do_not_jitter_during_ime_preedit() {
    let sample = "1231321 达娃是比 17, 啊导哇打完的，12，达瓦";
    let mut base = fixture(false);
    base.chat.draft = sample.into();
    base.chat.focus_draft_end = true;
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(false)));
    let mut target = Offscreen::new(1280.0, 800.0, 1.0).unwrap();
    settle(&mut ctx, &mut target, &mut app, 4);
    let plain = target.snapshot().pixels.clone();

    ctx.input.preedit = "a".into();
    ctx.input.preedit_cursor = Some((1, 1));
    ctx.frame(&mut target, &mut app);
    let composing = target.snapshot().pixels.clone();

    // Text line starts around y=672..702, x=410..700 covers "1231321 达娃是比 17, 啊导哇打完的，12"
    // well left of the trailing "达瓦a" preedit. Digits must stay pixel-identical during preedit.
    let w = 1280usize;
    let mut diff_px = 0usize;
    for y in 668..706 {
        for x in 408..690 {
            if plain[y * w + x] != composing[y * w + x] {
                diff_px += 1;
            }
        }
    }
    assert_eq!(
        diff_px, 0,
        "digits/text before IME preedit shifted or resized ({diff_px} changed pixels)"
    );
}
