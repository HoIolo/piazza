use cpui::{Context, Offscreen};

use super::model::{
    ControlledWindow, CuData, clear_synthetic_windows, runtime_dir, synthetic_window_id,
};
use crate::{skin, visual::Preview, visual_fixture::fixture};

#[test]
fn driver_cursor_suppresses_the_second_pointer() {
    assert!(!crate::config::host_visual_cursor(&serde_json::json!({"driverCursor":true})));
}

#[test]
fn resolves_bundled_ocu_runtime_and_replaces_synthetic_window_ids() {
    let dir = runtime_dir().expect("ocu-runtime should resolve in workspace");
    assert!(dir.join("proxy.mjs").is_file());
    assert!(dir.join("telemetry-tap.mjs").is_file());

    let mut data = CuData::default();
    let syn = synthetic_window_id("Calculator");
    data.app_to_window.insert("calculator".into(), syn);
    data.windows.insert(
        syn,
        ControlledWindow {
            window_id: syn,
            app_name: "Calculator".into(),
            title: String::new(),
            active: true,
            last_action: "正在点击".into(),
            updated_at: 42,
            stream_error: None,
        },
    );
    let carried = clear_synthetic_windows(&mut data, 200_001, &["Calculator", "计算器"]);
    assert_eq!(carried.unwrap().last_action, "正在点击");
    assert!(!data.windows.contains_key(&syn));
    assert_eq!(data.app_to_window.get("计算器").copied(), Some(200_001));
}

#[test]
fn preview_overlay_and_reopen_chip_render_cleanly() {
    let mut app = fixture(true);
    let mut pixels = vec![0u8; 160 * 100 * 4];
    for y in 0..100 {
        for x in 0..160 {
            let i = (y * 160 + x) * 4;
            pixels[i] = ((x * 255) / 160) as u8;
            pixels[i + 1] = ((y * 255) / 100) as u8;
            pixels[i + 2] = 180;
            pixels[i + 3] = 255;
        }
    }
    let bmp = cpui::Bitmap::from_rgba(160, 100, pixels).unwrap();
    app.cu.frames.insert(101, bmp);
    app.cu.windows.push(ControlledWindow {
        window_id: 101,
        app_name: "Google Chrome".into(),
        title: "Piazza Docs".into(),
        active: true,
        last_action: "正在点击".into(),
        updated_at: 100,
        stream_error: None,
    });
    let mut preview = Preview(app);
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let now = std::time::Instant::now();
    for i in 0..15 {
        ctx.input.time = Some(now + std::time::Duration::from_millis(i * 20));
        ctx.frame(&mut target, &mut preview);
    }
    if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
        let f = target.snapshot();
        let _ = crate::visual::write_preview(
            &std::path::Path::new(&dir).join("cu-open.ppm"),
            f.width,
            f.height,
            &f.pixels,
        );
    }
    preview.0.cu.preview_open = false;
    for i in 15..30 {
        ctx.input.time = Some(now + std::time::Duration::from_millis(i * 20));
        ctx.frame(&mut target, &mut preview);
    }
    if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
        let f = target.snapshot();
        let _ = crate::visual::write_preview(
            &std::path::Path::new(&dir).join("cu-reopen.ppm"),
            f.width,
            f.height,
            &f.pixels,
        );
    }
}
