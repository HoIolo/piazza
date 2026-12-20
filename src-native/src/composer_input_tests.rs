use cpui::{Context, Key, Offscreen, Rect};

use crate::{skin, visual::Preview, visual_fixture::fixture};

fn composer(width: f32, motion: f32) -> (Preview, Context, Offscreen) {
    let mut app = Preview(fixture(true));
    app.0.chat.focus_draft_end = true;
    let mut theme = skin::theme(false);
    theme.motion = motion;
    let target = Offscreen::new(width, 640.0, 1.0).unwrap();
    (app, Context::new(theme), target)
}

#[test]
fn composer_caret_tracks_spaces_with_mixed_text_and_ime() {
    let (mut app, mut ctx, mut target) = composer(1000.0, 0.0);
    ctx.frame(&mut target, &mut app);
    let mut step = |key: Option<Key>, text: &str, expected: &str| -> Rect {
        ctx.input.keys.extend(key);
        ctx.input.text.push_str(text);
        let out = ctx.frame(&mut target, &mut app);
        assert_eq!(app.0.chat.draft, expected);
        out.ime_area.expect("composer focused")
    };
    let start = step(None, "", "");
    let indent = step(Some(Key::Space), " ", " ");
    let zh = step(None, "中", " 中");
    let one = step(Some(Key::Space), " ", " 中 ");
    let two = step(Some(Key::Space), " ", " 中  ");
    let en = step(None, "A", " 中  A");
    let back = step(Some(Key::Left), "", " 中  A");
    let end = step(Some(Key::End), "", " 中  A");
    let tail = step(None, "  ", " 中  A  ");
    let erase = step(Some(Key::Backspace), "", " 中  A ");
    let lines = step(None, "\n  ", " 中  A \n  ");
    assert!(
        indent.x > start.x && two.x > one.x && one.x > zh.x,
        "caret x at start, indentation, Chinese, space, second space: {:?}",
        [start.x, indent.x, zh.x, one.x, two.x]
    );
    assert_eq!(back.x, two.x);
    assert_eq!(end.x, en.x);
    assert!(tail.x > erase.x && erase.x > en.x);
    assert!(lines.y > erase.y && lines.x > indent.x);
    ctx.input.preedit = "ni".into();
    ctx.input.preedit_cursor = Some((0, 2));
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.0.chat.draft, " 中  A \n  ");
}

#[test]
fn consecutive_spaces_move_the_painted_caret_and_clear_its_old_pixels() {
    let (mut app, mut ctx, mut target) = composer(1000.0, 0.0);
    ctx.frame(&mut target, &mut app);
    let mut previous = None;
    for _ in 0..5 {
        ctx.input.keys.push(Key::Space);
        ctx.input.text.push(' ');
        let caret = ctx.frame(&mut target, &mut app).ime_area.unwrap();
        let frame = target.snapshot();
        let y = (caret.y + caret.h * 0.4) as usize;
        let pixel = |x: usize| frame.pixels[y * frame.width as usize + x];
        let x = caret.x.round() as usize;
        let surface = pixel(x + 8);
        assert_ne!(pixel(x), surface, "no visible caret at {x}");
        if let Some(old) = previous {
            assert!(x > old);
            assert_eq!(pixel(old), surface, "stale caret at {old}");
        }
        previous = Some(x);
    }
    assert_eq!(app.0.chat.draft, "     ");
}

#[test]
fn composer_grows_on_wrap_reflows_and_shrinks_after_deletion() {
    let (mut app, mut ctx, mut target) = composer(850.0, 0.0);
    ctx.frame(&mut target, &mut app);
    let initial = ctx.frame(&mut target, &mut app).ime_area.unwrap();
    let text = "这里有一段自动换行的中文，里面也有 English 和空格。".repeat(5);
    ctx.input.text.push_str(&text);
    ctx.input.keys.extend([Key::SelectAll, Key::Left]);
    let wrapped = ctx.frame(&mut target, &mut app).ime_area.unwrap();
    assert_eq!(app.0.chat.draft, text);
    assert!(wrapped.y < initial.y);
    if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
        let f = target.snapshot();
        let path = std::path::Path::new(&dir).join("composer-wrapped.ppm");
        crate::visual::write_preview(&path, f.width, f.height, &f.pixels).unwrap();
    }
    let mut wide = Offscreen::new(1440.0, 640.0, 1.0).unwrap();
    let wider = ctx.frame(&mut wide, &mut app).ime_area.unwrap();
    assert!(wider.y > wrapped.y, "wrapped={wrapped:?} wider={wider:?}");
    ctx.input.keys.extend([Key::SelectAll, Key::Backspace]);
    let empty = ctx.frame(&mut target, &mut app).ime_area.unwrap();
    assert!(app.0.chat.draft.is_empty());
    assert_eq!(empty.y, initial.y);
    ctx.input.shift = true;
    ctx.input.keys.extend([Key::Enter, Key::Enter]);
    let bottom = ctx.frame(&mut target, &mut app).ime_area.unwrap();
    assert_eq!(app.0.chat.draft, "\n\n");
    ctx.input.shift = false;
    ctx.input.keys.extend([Key::SelectAll, Key::Left]);
    let top = ctx.frame(&mut target, &mut app).ime_area.unwrap();
    assert!(top.y < initial.y && bottom.y > initial.y);
}

#[test]
fn composer_caps_height_and_scrolls_until_typing_resumes() {
    let (mut app, mut ctx, mut target) = composer(1000.0, 0.0);
    ctx.frame(&mut target, &mut app);
    ctx.input.text.push_str(&"一段很长的文字。".repeat(100));
    let bottom = ctx.frame(&mut target, &mut app).ime_area.unwrap();
    ctx.input.pointer = Some((bottom.x, bottom.y + 2.0));
    ctx.input.scroll = -42.0;
    let scrolled = ctx.frame(&mut target, &mut app).ime_area.unwrap();
    assert!(scrolled.y > bottom.y, "{scrolled:?} vs {bottom:?}");
    assert_eq!(
        ctx.frame(&mut target, &mut app).ime_area.unwrap().y,
        scrolled.y
    );
    ctx.input.text.push('A');
    let resumed = ctx.frame(&mut target, &mut app).ime_area.unwrap();
    assert_eq!(resumed.y, bottom.y);
    ctx.input.keys.extend([Key::SelectAll, Key::Left]);
    let top = ctx.frame(&mut target, &mut app).ime_area.unwrap();
    let height = bottom.y - top.y + bottom.h;
    assert!((135.0..=160.0).contains(&height), "{height}");
}

#[test]
fn composer_animates_to_wrapped_height() {
    use std::time::{Duration, Instant};
    let (mut app, mut ctx, mut target) = composer(1000.0, 0.18);
    let start = Instant::now();
    let mut step = |ctx: &mut Context, ms| {
        ctx.input.time = Some(start + Duration::from_millis(ms));
        ctx.frame(&mut target, &mut app).ime_area.map(|r| r.y)
    };
    step(&mut ctx, 0);
    let initial = step(&mut ctx, 16).unwrap();
    ctx.input.text.push_str(&"测试输入框自动增高".repeat(24));
    ctx.input.keys.extend([Key::SelectAll, Key::Left]);
    let first = step(&mut ctx, 32).unwrap();
    let mid = step(&mut ctx, 80).unwrap();
    for tick in 6..15 {
        step(&mut ctx, tick * 16);
    }
    let last = step(&mut ctx, 240).unwrap();
    assert!(
        initial > first && first > mid && mid > last,
        "{initial} {first} {mid} {last}"
    );
    assert_eq!(step(&mut ctx, 320), Some(last));
}
