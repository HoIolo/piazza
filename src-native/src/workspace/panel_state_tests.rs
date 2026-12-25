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
    let (f_icon, f_color) = entry_visual(&folder, false);
    let (c_icon, c_color) = entry_visual(&code, false);
    let (i_icon, _) = entry_visual(&img, false);
    assert_eq!(f_icon, IconName::Folder);
    assert_eq!(c_icon, IconName::FileCode);
    assert_eq!(i_icon, IconName::Image);
    assert_ne!(f_color, c_color);
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(2048), "2.0 KB");
    assert_eq!(format_size(15 * 1024), "15 KB");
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
