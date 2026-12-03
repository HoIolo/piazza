use super::{PANEL_MIN_WIDTH, Panel, panel_tabs::Kind};
use crate::{skin, visual::Preview, visual_fixture::fixture};
use cpui::{Context, Key, Offscreen};

#[test]
fn reuses_regular_tabs_and_closes_the_workspace_with_its_last_tab() {
    let mut panel = Panel::default();
    panel.open_files();
    let files = panel.selected;
    panel.open_files();
    assert_eq!(panel.tabs.len(), 1);
    assert_eq!(panel.selected, files);
    panel.open_review();
    let review = panel.selected;
    let side = panel.open_tab(Kind::SideChat).id;
    panel.selected = review;
    panel.remove(review.unwrap());
    assert_eq!(panel.selected, Some(side));
    panel.remove(side);
    assert_eq!(panel.selected, files);
    panel.remove(files.unwrap());
    assert!(!panel.open);
    assert_eq!(panel.selected, None);
}

#[test]
fn the_empty_workspace_lists_the_same_tools_as_react() {
    assert_eq!(
        Kind::MENU.map(|kind| kind.meta().0),
        ["文件", "侧边聊天", "浏览器", "终端"]
    );
}

#[test]
fn the_resize_handle_tracks_the_pointer_and_accepts_home() {
    let mut app = Preview(fixture(false));
    app.0.panel.open = true;
    let mut context = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    context.frame(&mut target, &mut app);
    let original = app.0.panel.width;
    let x = 1200.0 - original + 4.0;
    context.input.pointer = Some((x, 429.0));
    context.frame(&mut target, &mut app);
    context.input.down = true;
    context.input.pressed = true;
    context.frame(&mut target, &mut app);
    context.input.pointer = Some((x - 48.0, 429.0));
    context.frame(&mut target, &mut app);
    assert_eq!(app.0.panel.width, original + 48.0);
    context.input.down = false;
    context.input.released = true;
    context.frame(&mut target, &mut app);
    context.input.keys.push(Key::Home);
    context.frame(&mut target, &mut app);
    context.frame(&mut target, &mut app);
    assert_eq!(app.0.panel.width, PANEL_MIN_WIDTH);
}

#[test]
#[ignore = "captures sidechat and terminal previews into PIAZZA_NATIVE_PREVIEW"]
fn capture_side_chat_and_terminal_views() {
    let dir = std::path::PathBuf::from(
        std::env::var("PIAZZA_NATIVE_PREVIEW").expect("PIAZZA_NATIVE_PREVIEW"),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = Preview(fixture(true));
    app.0.panel.open = true;
    app.0.panel.open_tab(Kind::SideChat);
    app.0.terminal_open = true;
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(true)
    });
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    for _ in 0..4 {
        ctx.frame(&mut target, &mut app);
    }
    let f = target.snapshot();
    crate::visual::write_preview(
        &dir.join("dark-sidechat-and-terminal.ppm"),
        f.width,
        f.height,
        &f.pixels,
    )
    .unwrap();
    // Narrow side chat to min width via Home key on resize handle
    let x = 1200.0 - app.0.panel.width + 4.0;
    ctx.input.pointer = Some((x, 429.0));
    ctx.frame(&mut target, &mut app);
    (ctx.input.down, ctx.input.pressed) = (true, true);
    ctx.frame(&mut target, &mut app);
    (ctx.input.down, ctx.input.pressed, ctx.input.released) = (false, false, true);
    ctx.frame(&mut target, &mut app);
    ctx.input.released = false;
    ctx.input.keys.push(Key::Home);
    ctx.frame(&mut target, &mut app);
    ctx.input.keys.clear();
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.0.panel.width, PANEL_MIN_WIDTH);
    let f2 = target.snapshot();
    crate::visual::write_preview(
        &dir.join("dark-sidechat-narrow-280.ppm"),
        f2.width,
        f2.height,
        &f2.pixels,
    )
    .unwrap();
    // Also capture Workspace Terminal tab in right panel
    app.0.panel.open_tab(Kind::Terminal);
    app.0.terminal_open = false;
    for _ in 0..4 {
        ctx.frame(&mut target, &mut app);
    }
    let f3 = target.snapshot();
    crate::visual::write_preview(
        &dir.join("dark-workspace-terminal.ppm"),
        f3.width,
        f3.height,
        &f3.pixels,
    )
    .unwrap();
}
