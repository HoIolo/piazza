use super::{PANEL_MIN_WIDTH, Panel, panel_tabs::Kind};
use crate::{skin, visual::Preview, visual_fixture::fixture};
use cpui::{Context, Key, Offscreen};

#[test]
fn bottom_terminal_reserves_its_height_after_opening() {
    let mut app = Preview(fixture(true));
    let pair = app.0.chat.messages[..2].to_vec();
    app.0.chat.messages = pair.into_iter().cycle().take(100).collect();
    app.0.terminal_height = 260.;
    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(1200., 820., 1.).unwrap();
    let start = std::time::Instant::now();
    for i in 0..24 {
        if i == 4 {
            app.0.terminal_open = true;
        }
        ctx.input.time = Some(start + std::time::Duration::from_millis(i * 40));
        ctx.frame(&mut target, &mut app);
    }
    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        crate::settings::visual::save(&target, "terminal-check");
    }
    let tree = ctx.accessibility();
    let b = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some("调整底部终端高度"))
        .unwrap()
        .1
        .bounds()
        .unwrap();
    let expected = 820. - skin::layout().small - app.0.terminal_height;
    assert!(
        (b.y0 as f32 - expected).abs() < 2.,
        "{b:?}, expected {expected}"
    );
}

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
fn file_icons_and_sizes_distinguish_folders_and_file_categories() {
    use super::file_icons::{entry_visual, format_size};
    use crate::files::WorkspaceEntry;
    use cpui::IconName;

    let folder = WorkspaceEntry {
        name: "src".into(),
        path: "src".into(),
        directory: true,
        size: None,
    };
    let code = WorkspaceEntry {
        name: "main.rs".into(),
        path: "src/main.rs".into(),
        directory: false,
        size: Some(2048),
    };
    let img = WorkspaceEntry {
        name: "logo.png".into(),
        path: "logo.png".into(),
        directory: false,
        size: Some(512),
    };
    let vid = WorkspaceEntry {
        name: "demo.mp4".into(),
        path: "demo.mp4".into(),
        directory: false,
        size: Some(57 * 1024 * 1024),
    };
    let (f_icon, f_color) = entry_visual(&folder, false);
    let (c_icon, c_color) = entry_visual(&code, false);
    let (i_icon, _) = entry_visual(&img, false);
    let (v_icon, _) = entry_visual(&vid, false);
    assert_eq!(f_icon, IconName::Folder);
    assert_eq!(c_icon, IconName::FileCode);
    assert_eq!(i_icon, IconName::Image);
    assert_eq!(v_icon, IconName::FileVideo);
    assert_ne!(f_color, c_color);
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(2048), "2.0 KB");
    assert_eq!(format_size(15 * 1024), "15 KB");
}

#[test]
fn file_pane_video_large_file_card_and_context_menu_actions() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("clips")).unwrap();
    std::fs::write(dir.path().join("movie.mp4"), vec![0u8; 700 * 1024]).unwrap();
    std::fs::write(dir.path().join("archive.bin"), vec![1u8; 600 * 1024]).unwrap();

    let mut app = Preview(fixture(false));
    app.0.cwd = dir.path().to_string_lossy().into_owned();
    app.0.panel = Panel::default();
    app.0.panel.open_files();

    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let pump = |ctx: &mut Context, target: &mut Offscreen, app: &mut Preview| {
        for _ in 0..8 {
            ctx.frame(target, app);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    pump(&mut ctx, &mut target, &mut app);

    let find = |ctx: &Context, label: &str| {
        ctx.accessibility().nodes.iter().find_map(|(_, n)| {
            n.label()
                .or_else(|| n.value())
                .filter(|t| *t == label)
                .and_then(|_| n.bounds())
        })
    };

    // Header exposes "在访达中打开" / "在资源管理器中打开".
    assert!(
        find(&ctx, super::file_icons::open_dir_label()).is_some(),
        "Files header should include open-in-file-manager button"
    );

    // Right-click video file row -> menu has 播放视频, 用默认应用打开, and reveal_label().
    let mp4_bounds = find(&ctx, "movie.mp4").expect("movie.mp4 row");
    ctx.input.pointer = Some((
        ((mp4_bounds.x0 + mp4_bounds.x1) * 0.5) as f32,
        ((mp4_bounds.y0 + mp4_bounds.y1) * 0.5) as f32,
    ));
    ctx.frame(&mut target, &mut app);
    ctx.input.secondary = true;
    ctx.frame(&mut target, &mut app);
    ctx.input.secondary = false;
    ctx.frame(&mut target, &mut app);

    assert!(find(&ctx, "播放视频").is_some(), "missing 播放视频 in file menu");
    assert!(
        find(&ctx, "用默认应用打开").is_some(),
        "missing 用默认应用打开 in file menu"
    );
    assert!(
        find(&ctx, super::file_icons::reveal_label()).is_some(),
        "missing reveal item in file menu"
    );
    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        crate::settings::visual::save(&target, "files-video-context-menu");
    }

    // Right-click folder row -> menu includes BOTH open_dir_label() and reveal_label().
    let folder_bounds = find(&ctx, "clips").expect("clips folder row");
    ctx.input.pointer = Some((
        ((folder_bounds.x0 + folder_bounds.x1) * 0.5) as f32,
        ((folder_bounds.y0 + folder_bounds.y1) * 0.5) as f32,
    ));
    ctx.frame(&mut target, &mut app);
    ctx.input.secondary = true;
    ctx.frame(&mut target, &mut app);
    ctx.input.secondary = false;
    ctx.frame(&mut target, &mut app);
    assert!(
        find(&ctx, super::file_icons::open_dir_label()).is_some(),
        "folder menu should offer open_dir_label()"
    );
    assert!(
        find(&ctx, super::file_icons::reveal_label()).is_some(),
        "folder menu should offer reveal_label()"
    );

    // Dismiss menu and open large non-media file -> shows friendly fallback card with buttons.
    ctx.input.keys.push(Key::Escape);
    ctx.frame(&mut target, &mut app);
    ctx.input.keys.clear();
    app.0.panel.open_file_preview("archive.bin".into());
    pump(&mut ctx, &mut target, &mut app);
    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        crate::settings::visual::save(&target, "files-large-fallback-card");
    }
    assert!(
        find(&ctx, "用默认应用打开").is_some(),
        "large/binary preview card should show 用默认应用打开 button"
    );
    assert!(
        find(&ctx, super::file_icons::reveal_label()).is_some(),
        "large/binary preview card should show reveal button"
    );

    // Open video file -> enters built-in video preview with MP4 badge, comfortable wider width,
    // and toolbar actions that stay within bounds even when narrowed.
    let tree_width = app.0.panel.width;
    app.0.panel.open_file_preview("movie.mp4".into());
    pump(&mut ctx, &mut target, &mut app);
    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        crate::settings::visual::save(&target, "files-video-preview");
    }
    assert!(
        (480.0..=540.0).contains(&app.0.panel.width) && app.0.panel.width > tree_width,
        "video preview should auto-expand right panel to a balanced 480..=540 width (got {}, tree was {})",
        app.0.panel.width,
        tree_width
    );
    assert!(
        ctx.accessibility()
            .nodes
            .iter()
            .any(|(_, n)| n.value().is_some_and(|v| v.contains("MP4 ·"))),
        "video preview should show MP4 metadata pill"
    );
    assert!(
        find(&ctx, "用默认应用打开").is_some(),
        "video preview should expose 用默认应用打开"
    );
    assert!(
        find(&ctx, super::file_icons::reveal_label()).is_some(),
        "video preview should expose reveal button"
    );

    // Holding/dragging the resize handle while previewing video must NEVER collapse viewport
    // bounds to 0x0 (which previously hid the WebView), and narrowing to MIN_WIDTH keeps all
    // toolbar buttons strictly inside the panel.
    let handle_x = 1200.0 - app.0.panel.width + 4.0;
    ctx.input.pointer = Some((handle_x, 420.0));
    ctx.frame(&mut target, &mut app);
    (ctx.input.down, ctx.input.pressed) = (true, true);
    ctx.frame(&mut target, &mut app);
    ctx.input.pressed = false;
    // Hold stationary for several frames (long-press on resize handle): viewport bounds must stay valid!
    for _ in 0..4 {
        ctx.frame(&mut target, &mut app);
        let b = app.0.panel.tabs[0]
            .media_bounds()
            .expect("media viewport bounds while holding resize handle");
        assert!(
            b.w > 200.0 && b.h > 200.0,
            "media viewport collapsed during resize hold (would hide video!): {b:?}"
        );
    }
    ctx.input.pointer = Some((handle_x + 220.0, 420.0));
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
        let b = app.0.panel.tabs[0]
            .media_bounds()
            .expect("media viewport bounds while dragging resize handle");
        assert!(
            b.w > 200.0 && b.h > 200.0,
            "media viewport collapsed during resize drag: {b:?}"
        );
    }
    (ctx.input.down, ctx.input.released) = (false, true);
    ctx.frame(&mut target, &mut app);
    ctx.input.released = false;
    pump(&mut ctx, &mut target, &mut app);
    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        crate::settings::visual::save(&target, "files-video-preview-narrow");
    }
    let open_btn = find(&ctx, "打开")
        .or_else(|| find(&ctx, "用默认应用打开"))
        .expect("narrow video preview should still show open button");
    assert!(
        (open_btn.x1 as f32) <= 1200.0 - 8.0,
        "video toolbar button must not clip past right panel edge: {open_btn:?}"
    );

    // Clicking back returns to tree view and stops media preview.
    let back_btn = find(&ctx, "返回文件列表").expect("back button");
    ctx.input.pointer = Some((
        ((back_btn.x0 + back_btn.x1) * 0.5) as f32,
        ((back_btn.y0 + back_btn.y1) * 0.5) as f32,
    ));
    ctx.frame(&mut target, &mut app);
    (ctx.input.down, ctx.input.pressed) = (true, true);
    ctx.frame(&mut target, &mut app);
    (ctx.input.down, ctx.input.pressed, ctx.input.released) = (false, false, true);
    ctx.frame(&mut target, &mut app);
    ctx.input.released = false;
    pump(&mut ctx, &mut target, &mut app);
    assert!(
        !app.0.panel.tabs[0].is_video_preview(),
        "returning to file tree should leave video preview state"
    );
}

#[test]
fn side_chat_header_has_ample_width_at_default_and_min_panel_sizes() {
    let mut app = Preview(fixture(false));
    // Test unconfigured default width independent of any user settings.json preference.
    app.0.panel = Panel::default();
    app.0.panel.open = true;
    app.0.panel.open_tab(Kind::SideChat);
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    #[cfg(not(target_os = "macos"))]
    assert!(
        app.0.panel.width >= 440.0,
        "default Windows right panel should comfortably fit SideChat header, got {}",
        app.0.panel.width
    );
    assert!(app.0.panel.width >= PANEL_MIN_WIDTH);
}

#[test]
fn file_pane_renders_tree_expansion_without_category_headers_and_context_menu() {
    let dir = std::env::temp_dir().join(format!("piazza-files-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::create_dir_all(dir.join("empty_dir")).unwrap();
    std::fs::create_dir_all(dir.join("src").join("components")).unwrap();
    std::fs::write(dir.join("docs").join("guide.md"), "# Guide\n").unwrap();
    std::fs::write(dir.join("src").join("main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(
        dir.join("src").join("components").join("App.tsx"),
        "export const App = () => null\n",
    )
    .unwrap();
    std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    std::fs::write(dir.join("README.md"), "# Demo\n").unwrap();
    std::fs::write(dir.join("logo.png"), vec![0u8; 2048]).unwrap();

    let mut app = Preview(fixture(false));
    app.0.panel = Panel::default();
    app.0.cwd = dir.to_string_lossy().into_owned();
    app.0.panel.open_files();
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let pump = |ctx: &mut Context, target: &mut Offscreen, app: &mut Preview| {
        for _ in 0..8 {
            ctx.frame(target, app);
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
    };
    pump(&mut ctx, &mut target, &mut app);
    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        crate::settings::visual::save(&target, "files-tree-collapsed");
    }

    // Helper to click a row by Y coordinate inside the right file panel
    let panel_x = 1200.0 - app.0.panel.width + 120.0;
    let click_at = |ctx: &mut Context, target: &mut Offscreen, app: &mut Preview, y: f32| {
        ctx.input.pointer = Some((panel_x, y));
        ctx.frame(target, app);
        ctx.input.down = true;
        ctx.input.pressed = true;
        ctx.frame(target, app);
        ctx.input.pressed = false;
        ctx.input.down = false;
        ctx.input.released = true;
        ctx.frame(target, app);
        ctx.input.released = false;
        pump(ctx, target, app);
    };

    // Root order (no section headers!): 0=docs, 1=empty_dir, 2=src, 3=Cargo.toml, 4=logo.png, 5=README.md
    // List starts around y=132, each row is 30px tall -> row 2 ("src") center ≈ 207
    let list_top = 132.0;
    let row_h = skin::layout().nav_row;
    // Expand "src" (row index 2)
    click_at(&mut ctx, &mut target, &mut app, list_top + row_h * 2.5);
    // Expand "src/components" (now row index 3)
    click_at(&mut ctx, &mut target, &mut app, list_top + row_h * 3.5);
    // Expand "empty_dir" (row index 1) to verify empty placeholder row too
    click_at(&mut ctx, &mut target, &mut app, list_top + row_h * 1.5);

    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        crate::settings::visual::save(&target, "files-tree-expanded-light");
    }

    // Right-click on row 0 ("docs") to verify context menu still works cleanly
    ctx.input.pointer = Some((panel_x, list_top + row_h * 0.5));
    ctx.frame(&mut target, &mut app);
    ctx.input.secondary = true;
    ctx.frame(&mut target, &mut app);
    ctx.input.secondary = false;
    ctx.frame(&mut target, &mut app);
    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        crate::settings::visual::save(&target, "files-pane-context-menu");
    }

    let _ = std::fs::remove_dir_all(&dir);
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
#[test]
fn html_preview_uses_browser_and_source_scrolls() {
    let mut panel = Panel::default();
    panel.open_file_preview("index.HTM".into());
    assert!(panel.tabs[0].kind == Kind::Browser);
    let dir = tempfile::tempdir().unwrap();
    let name = "page.html";
    let html = format!(
        "<!doctype html>\n<html lang=\"zh-CN\">\n<div title=\"{}\">END_MARKER</div>\n{}",
        "abcdef".repeat(25),
        "<p>测试</p>\n".repeat(180)
    );
    std::fs::write(dir.path().join(name), html).unwrap();
    let mut app = Preview(fixture(false));
    app.0.cwd = dir.path().to_string_lossy().into_owned();
    app.0.panel = Panel::default();
    app.0.panel.open_files();
    app.0.panel.tabs[0].open_file(name.into());
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1200., 820., 1.).unwrap();
    let pump = |ctx: &mut Context, target: &mut Offscreen, app: &mut Preview| {
        for _ in 0..10 {
            ctx.frame(target, app);
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
    };
    pump(&mut ctx, &mut target, &mut app);
    let snapshot = |t: &Offscreen, n: &str| {
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            crate::settings::visual::save(t, n);
        }
    };

    let marker = |ctx: &Context| {
        ctx.accessibility().nodes.iter().find_map(|(_, n)| {
            (n.label() == Some("END_MARKER") || n.value() == Some("END_MARKER"))
                .then(|| n.bounds())
                .flatten()
        })
    };
    snapshot(&target, "source-start");
    // With both side panes open, the question stays on one line above the folder.
    let title = ctx
        .accessibility()
        .nodes
        .iter()
        .find_map(|(_, n)| {
            (n.label() == Some("今天想开发什么？") || n.value() == Some("今天想开发什么？"))
                .then(|| n.bounds())
                .flatten()
        })
        .expect("compact project heading");
    assert!(title.y1 - title.y0 < 45. && title.x0 >= 275. && title.x1 <= 745.);
    assert!(marker(&ctx).is_none_or(|b| b.x0 > 1200.));
    ctx.input.pointer = Some((1000., 300.));
    ctx.input.scroll_x = 1800.;
    pump(&mut ctx, &mut target, &mut app);
    snapshot(&target, "source-end");
    assert!(
        marker(&ctx).is_some_and(|b| b.x0 > 745. && b.x1 <= 1200.),
        "{:?}",
        marker(&ctx)
    );
    let b = ctx
        .accessibility()
        .nodes
        .iter()
        .find_map(|(_, n)| (n.label() == Some("换行")).then(|| n.bounds()).flatten())
        .unwrap();
    ctx.input.pointer = Some((((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32));
    ctx.frame(&mut target, &mut app);
    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.frame(&mut target, &mut app);
    ctx.input.down = false;
    ctx.input.released = true;
    ctx.frame(&mut target, &mut app);
    pump(&mut ctx, &mut target, &mut app);
    snapshot(&target, "source-wrap");
    assert!(
        marker(&ctx).is_some_and(|b| b.x0 > 745. && b.x1 <= 1200. && b.y0 > 190.),
        "{:?}",
        marker(&ctx)
    );
}

#[test]
fn browser_stays_hidden_with_clean_placeholder_while_panel_animates_open() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("demo.html"), "<h1>demo</h1>").unwrap();
    let mut app = Preview(fixture(false));
    app.0.cwd = dir.path().to_string_lossy().into_owned();
    app.0.panel = Panel::default();
    let mut theme = skin::theme(false);
    theme.motion = 0.28;
    let mut ctx = Context::new(theme);
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let start = std::time::Instant::now();

    // Frame 0: panel is closed so the open transition animates from 0 -> 1.
    ctx.input.time = Some(start);
    ctx.frame(&mut target, &mut app);
    app.0.panel.open_file_preview("demo.html".into());

    // Mid-animation (~80ms into 280ms slide-in): panel width is not yet settled,
    // so Browser must keep the native WebView hidden and paint its loading placeholder.
    for step in 1..=2 {
        ctx.input.time = Some(start + std::time::Duration::from_millis(step * 40));
        ctx.frame(&mut target, &mut app);
    }
    assert!(
        !app.0.panel.sizing.settled(),
        "panel should still be animating at 80ms"
    );
    let labels: Vec<String> = ctx
        .accessibility()
        .nodes
        .iter()
        .filter_map(|(_, n)| n.label().or_else(|| n.value()).map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|l| l.contains("正在加载页面")),
        "expected browser placeholder while panel animates open, got: {labels:?}"
    );
    assert!(
        labels.iter().any(|l| l.contains("在默认浏览器中打开")),
        "expected external browser open button in toolbar, got: {labels:?}"
    );
}

#[test]
fn wide_unwrapped_source_pins_vertical_scrollbar_at_visible_right_edge() {
    let dir = tempfile::tempdir().unwrap();
    let name = "wide.html";
    let html = format!(
        "<!doctype html>\n<div data-wide=\"{}\">WIDE</div>\n{}",
        "abcdef1234567890".repeat(20),
        "<p>line</p>\n".repeat(160)
    );
    std::fs::write(dir.path().join(name), html).unwrap();
    let mut app = Preview(fixture(false));
    app.0.cwd = dir.path().to_string_lossy().into_owned();
    app.0.panel = Panel::default();
    app.0.panel.open_files();
    app.0.panel.tabs[0].open_file(name.into());
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    // Hover over the right source viewer pane without scrolling horizontally.
    ctx.input.pointer = Some((950.0, 320.0));
    for _ in 0..8 {
        ctx.frame(&mut target, &mut app);
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    let snap = target.snapshot();
    // Locate the right edge of the code card and verify the vertical scrollbar thumb is drawn
    // inside the visible right strip (x in 1170..1195) rather than offscreen at x ~ 2400.
    let bg = snap.pixels[(200 * snap.width + 950) as usize];
    let mut thumb_pixels = 0usize;
    for y in 120..300 {
        for x in 1172..1190 {
            if snap.pixels[(y * snap.width + x) as usize] != bg {
                thumb_pixels += 1;
            }
        }
    }
    assert!(
        thumb_pixels > 40,
        "expected visible vertical scrollbar thumb near right edge of code card at scroll_x=0, found only {thumb_pixels} non-bg pixels"
    );
}

#[test]
fn browser_toolbar_tooltips_render_above_buttons_never_over_webview() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("demo.html"), "<h1>demo</h1>").unwrap();
    let mut app = Preview(fixture(false));
    app.0.cwd = dir.path().to_string_lossy().into_owned();
    app.0.panel = Panel::default();
    app.0.panel.open_file_preview("demo.html".into());
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let start = std::time::Instant::now();
    ctx.input.time = Some(start);
    for _ in 0..4 {
        ctx.frame(&mut target, &mut app);
    }

    for btn_label in ["在默认浏览器中打开", "源码"] {
        let btn_bounds = ctx
            .accessibility()
            .nodes
            .iter()
            .find_map(|(_, n)| {
                (n.role() == cpui::accesskit::Role::Button && n.label() == Some(btn_label))
                    .then(|| n.bounds())
                    .flatten()
            })
            .unwrap_or_else(|| panic!("missing browser toolbar button {btn_label}"));
        let cx = ((btn_bounds.x0 + btn_bounds.x1) / 2.0) as f32;
        let cy = ((btn_bounds.y0 + btn_bounds.y1) / 2.0) as f32;

        ctx.input.pointer = Some((cx, cy));
        ctx.input.time = Some(start + std::time::Duration::from_millis(50));
        ctx.frame(&mut target, &mut app);
        ctx.input.time = Some(start + std::time::Duration::from_millis(250));
        ctx.frame(&mut target, &mut app);

        let tip_bounds = ctx
            .accessibility()
            .nodes
            .iter()
            .find_map(|(_, n)| {
                (n.role() == cpui::accesskit::Role::Tooltip)
                    .then(|| n.bounds())
                    .flatten()
            })
            .unwrap_or_else(|| panic!("tooltip did not appear for {btn_label}"));
        assert!(
            tip_bounds.y1 <= btn_bounds.y0 + 0.5,
            "tooltip for {btn_label} must sit ABOVE toolbar button so native WebView never occludes it (tip={tip_bounds:?}, btn={btn_bounds:?})"
        );
        assert!(
            tip_bounds.x1 <= 1200.0 - 3.5 && tip_bounds.x0 >= 3.5,
            "tooltip for {btn_label} must stay clamped inside window bounds (tip={tip_bounds:?})"
        );
    }
}

#[test]
fn popup_overlaps_reports_open_popover_and_occluding_overlay_same_frame() {
    struct ProbeApp {
        show_overlay: bool,
        overlapped: bool,
    }
    impl cpui::App for ProbeApp {
        fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
            let webview_rect = cpui::Rect::new(700.0, 100.0, 480.0, 680.0);
            self.overlapped = ui.popup_overlaps(webview_rect);
            if self.show_overlay {
                ui.overlay(cpui::Place::Exact(850.0, 120.0))
                    .occludes_native()
                    .size(300.0, 200.0)
                    .children(|ui| {
                        ui.text("floating preview");
                    });
            }
        }
    }
    let mut app = ProbeApp {
        show_overlay: false,
        overlapped: false,
    };
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut app);
    assert!(!app.overlapped);

    // Same frame the occluding overlay appears, relayout re-runs pass 2 so popup_overlaps is true immediately.
    app.show_overlay = true;
    ctx.frame(&mut target, &mut app);
    assert!(
        app.overlapped,
        "popup_overlaps must report true on the exact opening frame of an overlapping overlay"
    );

    // Closing clears overlap on the same frame too.
    app.show_overlay = false;
    ctx.frame(&mut target, &mut app);
    assert!(!app.overlapped);
}

#[test]
fn right_panel_follows_session_switch_and_folds_smoothly_when_target_closed() {
    let cwd = r"C:\Users\admin\Desktop".to_owned();
    let s1 = r"C:\Users\admin\.pi\agent\sessions\s1.jsonl".to_owned();
    let s2 = r"C:\Users\admin\.pi\agent\sessions\s2.jsonl".to_owned();
    let mut app = Preview(fixture(false));
    app.0.cwd = cwd.clone();
    app.0.selected = Some(s1.clone());
    app.0.chat.session_file = Some(s1.clone());
    app.0.chat.session_persisted = true;
    app.0.panel = Panel::default();
    app.0.panel.open = true;
    let s1_side = app.0.panel.open_tab(Kind::SideChat).id;

    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let start = std::time::Instant::now();
    for i in 0..16 {
        ctx.input.time = Some(start + std::time::Duration::from_millis(i * 30));
        ctx.frame(&mut target, &mut app);
    }
    let open_w = app.0.panel.width;
    assert!(
        open_w >= PANEL_MIN_WIDTH,
        "s1 panel should be open (w={open_w})"
    );

    // Switching to s2 (which never opened the right panel) folds the panel smoothly without flashing launcher.
    let waker = cpui::Waker::new(|| {});
    app.0
        .switch_to(cwd.clone(), Some(s2.clone()), "会话2".into(), &waker);
    assert!(!app.0.panel.open);
    assert!(app.0.panel.tabs.is_empty());
    assert_eq!(app.0.panel.sessions.len(), 1);

    // Mid-collapse frame: width smoothly shrinks (not hard-cut to 0) and launcher does not appear.
    ctx.input.time = Some(start + std::time::Duration::from_millis(16 * 30 + 60));
    ctx.frame(&mut target, &mut app);
    let mid_w = app.0.panel.width;
    assert!(
        mid_w > 1.0 && mid_w < open_w,
        "expected smooth collapse mid-frame (mid={mid_w}, open={open_w})"
    );
    let launcher_flashed = ctx
        .accessibility()
        .nodes
        .iter()
        .any(|(_, n)| n.label() == Some("侧边聊天"));
    assert!(
        !launcher_flashed,
        "empty launcher must not flash while panel collapses on session switch"
    );

    // After collapse finishes, width reaches 0.
    for i in 1..=16 {
        ctx.input.time = Some(start + std::time::Duration::from_millis(16 * 30 + 60 + i * 35));
        ctx.frame(&mut target, &mut app);
    }
    assert!(
        app.0.panel.width < 1.0,
        "s2 panel should be fully collapsed (w={})",
        app.0.panel.width
    );

    // Open Files on s2 -> gets a globally unique tab ID distinct from s1's SideChat.
    app.0.panel.open_files();
    let s2_files = app.0.panel.selected.expect("s2 files tab");
    assert_ne!(s2_files, s1_side);

    // Switch back to s1 -> restores s1's SideChat tab and open state, while parking s2's Files.
    app.0
        .switch_to(cwd.clone(), Some(s1.clone()), "会话1".into(), &waker);
    assert!(app.0.panel.open);
    assert_eq!(app.0.panel.selected, Some(s1_side));
    assert_eq!(app.0.panel.tabs.len(), 1);
    assert!(app.0.panel.tabs[0].kind == Kind::SideChat);

    // Switch back to s2 -> restores s2's Files tab.
    app.0
        .switch_to(cwd.clone(), Some(s2.clone()), "会话2".into(), &waker);
    assert!(app.0.panel.open);
    assert_eq!(app.0.panel.selected, Some(s2_files));
    assert_eq!(app.0.panel.tabs.len(), 1);
    assert!(app.0.panel.tabs[0].kind == Kind::Files);

    // Fresh new session (None) starts collapsed with empty tabs; s2 stays parked.
    app.0.switch_to(cwd.clone(), None, String::new(), &waker);
    assert!(!app.0.panel.open);
    assert!(app.0.panel.tabs.is_empty());
    assert_eq!(app.0.panel.sessions.len(), 2);

    // Deleting s1 forgets its parked panel.
    app.0.panel.forget_session(&s1);
    assert_eq!(app.0.panel.sessions.len(), 1);
    app.0
        .switch_to(cwd.clone(), Some(s1), "会话1".into(), &waker);
    assert!(!app.0.panel.open);
    assert!(app.0.panel.tabs.is_empty());
}

#[test]
fn collapsed_panel_preserves_tabs_per_session_and_never_evicts_busy_side_chat() {
    let cwd = r"C:\Users\admin\Desktop";
    let s_busy = r"C:\Users\admin\.pi\agent\sessions\busy.jsonl";
    let s_collapsed = r"C:\Users\admin\.pi\agent\sessions\collapsed.jsonl";

    let mut panel = Panel::default();
    // Session 1: open SideChat, mark busy, then switch away.
    panel.open = true;
    let busy_id = panel.open_tab(Kind::SideChat).id;
    panel.tabs[0].set_busy_for_test(true);

    // Switch to session 2, open Files, collapse without closing tab.
    panel.switch_session(cwd, Some(s_busy), cwd, Some(s_collapsed));
    assert!(!panel.open);
    assert!(panel.tabs.is_empty());
    assert!(panel.parked_status_for(cwd, s_busy).running);
    assert!(panel.project_running(cwd, cwd));
    panel.open_files();
    let files_id = panel.selected;
    panel.open = false;

    // Switch through 16 more idle sessions to trigger idle LRU eviction.
    let mut prev = s_collapsed.to_owned();
    for i in 0..16 {
        let next = format!(r"C:\Users\admin\.pi\agent\sessions\idle-{i}.jsonl");
        panel.switch_session(cwd, Some(&prev), cwd, Some(&next));
        panel.open_files();
        prev = next;
    }
    panel.switch_session(cwd, Some(&prev), cwd, None);

    // Busy side chat must NEVER be evicted and still reports running status.
    assert!(panel.parked_status_for(cwd, s_busy).running);
    panel.switch_session(cwd, None, cwd, Some(s_busy));
    assert!(panel.open);
    assert_eq!(panel.selected, Some(busy_id));
    assert!(panel.active_status().running);

    // Verify collapsed session with tabs kept its collapsed open=false state when parked & restored.
    panel.switch_session(cwd, Some(s_busy), cwd, Some(s_collapsed));
    panel.open_files();
    let collapsed_id = panel.selected;
    panel.open = false;
    panel.switch_session(cwd, Some(s_collapsed), cwd, Some(s_busy));
    panel.switch_session(cwd, Some(s_busy), cwd, Some(s_collapsed));
    assert!(!panel.open);
    assert_eq!(panel.selected, collapsed_id);
    assert_eq!(panel.tabs.len(), 1);
    let _ = files_id;
}
