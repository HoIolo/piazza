use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use cpui::{Context, Offscreen};

use crate::{config, skin, skin_presets, visual::Preview, visual_fixture::fixture};

#[test]
#[ignore = "requires an isolated PIAZZA_DATA_DIR below a PiazzaLayout temporary directory"]
fn selecting_a_theme_updates_the_window_and_settings_file() {
    let path = PathBuf::from(std::env::var_os("PIAZZA_DATA_DIR").expect("isolated data path"));
    assert!(path.starts_with(std::env::temp_dir()));
    assert!(path.components().any(|component| {
        component
            .as_os_str()
            .to_string_lossy()
            .starts_with("PiazzaLayout-")
    }));
    let mut app = Preview(fixture(false));
    app.0.settings.open_default();
    let mut context = Context::new(skin::theme(false));
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let start = Instant::now();
    for frame in 0..16 {
        context.input.time = Some(start + Duration::from_millis(frame * 20));
        context.frame(&mut target, &mut app);
    }
    context.input.pointer = Some((510.0, 300.0));
    context.input.time = Some(start + Duration::from_millis(320));
    context.frame(&mut target, &mut app);
    context.input.down = true;
    context.input.pressed = true;
    context.input.time = Some(start + Duration::from_millis(340));
    context.frame(&mut target, &mut app);
    context.input.down = false;
    context.input.released = true;
    context.input.time = Some(start + Duration::from_millis(360));
    context.frame(&mut target, &mut app);

    let saved = config::read_json(&config::settings_path().unwrap()).unwrap();
    assert_eq!(saved["appearance"]["preset"], "catppuccin");
    let expected = skin_presets::color(&skin_presets::find("catppuccin").light.surface);
    assert_eq!(skin::palette(false).canvas, expected);
    skin::set_customization(&skin_presets::Customization::default());
}

#[test]
#[ignore = "captures the 4 aligned capability settings tabs into PIAZZA_NATIVE_PREVIEW"]
fn capture_capability_settings_tabs() {
    let dir = PathBuf::from(std::env::var_os("PIAZZA_NATIVE_PREVIEW").expect("preview dir"));
    for tab in ["models", "memory", "skills", "mcp"] {
        let mut app = Preview(fixture(false));
        app.0.settings.open_tab(tab);
        let mut context = Context::new(skin::theme(true));
        let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
        let start = Instant::now();
        for i in 0..16 {
            context.input.time = Some(start + Duration::from_millis(i * 20));
            context.frame(&mut target, &mut app);
        }
        let frame = target.snapshot();
        crate::visual::write_preview(
            &dir.join(format!("dark-settings-{tab}.ppm")),
            frame.width,
            frame.height,
            &frame.pixels,
        )
        .unwrap();
    }
    // Also capture an open modal dialog (点击「自定义服务商」并打开「编辑/添加」弹窗).
    let mut app = Preview(fixture(false));
    app.0.settings.open_tab("memory");
    let mut context = Context::new(skin::theme(true));
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let start = Instant::now();
    for i in 0..16 {
        context.input.time = Some(start + Duration::from_millis(i * 20));
        context.frame(&mut target, &mut app);
    }
    // Click「+ 新建记忆」at top-right of memory toolbar (~1095, 513).
    for (frame, down, pressed, released) in [
        (16, false, false, false),
        (17, true, true, false),
        (18, false, false, true),
    ] {
        context.input.pointer = Some((1095.0, 513.0));
        context.input.down = down;
        context.input.pressed = pressed;
        context.input.released = released;
        context.input.time = Some(start + Duration::from_millis(frame * 20));
        context.frame(&mut target, &mut app);
    }
    for i in 19..32 {
        context.input.pressed = false;
        context.input.released = false;
        context.input.time = Some(start + Duration::from_millis(i * 20));
        context.frame(&mut target, &mut app);
    }
    let frame = target.snapshot();
    crate::visual::write_preview(
        &dir.join("dark-settings-memory-dialog.ppm"),
        frame.width,
        frame.height,
        &frame.pixels,
    )
    .unwrap();
    // Capture ModelDialog with ThinkingLevelField (custom providers tab -> edit first model -> expand advanced).
    let mut app = Preview(fixture(false));
    app.0.settings.open_tab("models");
    let mut context = Context::new(skin::theme(true));
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let start = Instant::now();
    for i in 0..16 {
        context.input.time = Some(start + Duration::from_millis(i * 20));
        context.frame(&mut target, &mut app);
    }
    let click =
        |ctx: &mut Context, tgt: &mut Offscreen, a: &mut Preview, base: u64, x: f32, y: f32| {
            for (k, down, p, r) in [
                (0, false, false, false),
                (1, true, true, false),
                (2, false, false, true),
            ] {
                ctx.input.pointer = Some((x, y));
                (ctx.input.down, ctx.input.pressed, ctx.input.released) = (down, p, r);
                ctx.input.time = Some(start + Duration::from_millis((base + k) * 20));
                ctx.frame(tgt, a);
            }
            (ctx.input.pressed, ctx.input.released) = (false, false);
            for k in 3..14 {
                ctx.input.time = Some(start + Duration::from_millis((base + k) * 20));
                ctx.frame(tgt, a);
            }
        };
    // Click「自定义服务商」segment (~495, 145), then click first model Edit pencil (~1083, 308).
    click(&mut context, &mut target, &mut app, 16, 495.0, 145.0);
    click(&mut context, &mut target, &mut app, 30, 1083.0, 308.0);
    let frame = target.snapshot();
    crate::visual::write_preview(
        &dir.join("dark-settings-model-dialog.ppm"),
        frame.width,
        frame.height,
        &frame.pixels,
    )
    .unwrap();
}
