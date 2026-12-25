use cpui::{Context, Offscreen};

use super::model::{
    ControlledWindow, CuData, clear_synthetic_windows, runtime_dir, synthetic_window_id,
};
use crate::{skin, visual::Preview, visual_fixture::fixture};

#[test]
fn decodes_both_png_and_macos_jpeg_frames() {
    let png = include_bytes!("../../icons/128x128.png");
    let bmp = super::decode_bitmap(png).expect("png frame should decode");
    assert_eq!(bmp.size(), (128, 128));
    // Minimal valid 1x1 baseline JPEG (what macOS OcuOverlayHelper emits via `"jpeg"`).
    const JPEG_1X1: &[u8] = &[
        0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00,
        0x01, 0x00, 0x01, 0x00, 0x00, 0xff, 0xdb, 0x00, 0x43, 0x00, 0x08, 0x06, 0x06, 0x07, 0x06,
        0x05, 0x08, 0x07, 0x07, 0x07, 0x09, 0x09, 0x08, 0x0a, 0x0c, 0x14, 0x0d, 0x0c, 0x0b, 0x0b,
        0x0c, 0x19, 0x12, 0x13, 0x0f, 0x14, 0x1d, 0x1a, 0x1f, 0x1e, 0x1d, 0x1a, 0x1c, 0x1c, 0x20,
        0x24, 0x2e, 0x27, 0x20, 0x22, 0x2c, 0x23, 0x1c, 0x1c, 0x28, 0x37, 0x29, 0x2c, 0x30, 0x31,
        0x34, 0x34, 0x34, 0x1f, 0x27, 0x39, 0x3d, 0x38, 0x32, 0x3c, 0x2e, 0x33, 0x34, 0x32, 0xff,
        0xc0, 0x00, 0x0b, 0x08, 0x00, 0x01, 0x00, 0x01, 0x01, 0x01, 0x11, 0x00, 0xff, 0xc4, 0x00,
        0x14, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x08, 0xff, 0xc4, 0x00, 0x14, 0x10, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xda, 0x00, 0x08,
        0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, 0x7f, 0x00, 0xff, 0xd9,
    ];
    let jpg = super::decode_bitmap(JPEG_1X1).expect("jpeg frame should decode");
    assert_eq!(jpg.size(), (1, 1));
}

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
