use super::{KEY, TITLE};
use crate::{config, skin, visual::Preview, visual_fixture::fixture};
use cpui::{
    Context, Offscreen,
    accesskit::{Role, Toggled},
};
use serde_json::json;
use std::time::{Duration, Instant};

fn exercise_switch(initial: bool, memory: bool, expected: bool) {
    let mut app = Preview(fixture(false));
    app.0.settings.open_tab("utilities");
    let (mut ctx, mut target) = (
        Context::new(skin::theme(initial)),
        Offscreen::new(1080.0, 720.0, 1.0).unwrap(),
    );
    let start = Instant::now();
    for frame in 0..16 {
        ctx.input.time = Some(start + Duration::from_millis(frame * 20));
        ctx.frame(&mut target, &mut app);
    }
    let tree = ctx.accessibility();
    let (_, switch) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Switch && node.label() == Some(TITLE))
        .expect("RSI switch on the utility settings page");
    assert_eq!(switch.toggled(), Some(Toggled::from(initial)));
    assert_eq!(switch.is_disabled(), !memory && !initial);
    if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
        let name = format!("settings-rsi-{initial}-{memory}.ppm");
        let f = target.snapshot();
        crate::visual::write_preview(
            &std::path::Path::new(&dir).join(name),
            f.width,
            f.height,
            &f.pixels,
        )
        .unwrap();
    }
    let b = switch.bounds().unwrap();
    ctx.input.pointer = Some((((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32));
    for frame in 16..20 {
        ctx.input.time = Some(start + Duration::from_millis(frame * 20));
        ctx.input.pressed = frame == 17;
        ctx.input.down = frame == 17;
        ctx.input.released = frame == 18;
        ctx.frame(&mut target, &mut app);
    }
    let saved = config::read_json(&config::settings_path().unwrap()).unwrap();
    assert_eq!(saved[KEY].as_bool().unwrap_or(false), expected);
    assert_eq!(saved["other"], "keep");
    assert!(!app.0.settings.take_runtime_change(true));
}

#[test]
#[ignore = "requires a fresh temporary PIAZZA_DATA_DIR under PiazzaLayout-*"]
fn toggles_rsi_without_reconnecting_and_restores_from_disk() {
    let path = config::settings_path().unwrap();
    assert!(path.starts_with(std::env::temp_dir()));
    assert!(
        path.components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with("PiazzaLayout-"))
    );
    assert!(!path.exists());
    config::write_json(&path, &json!({"other":"keep"})).unwrap();
    exercise_switch(false, true, true);
    exercise_switch(true, true, false);
    config::write_json(&path, &json!({"other":"keep","memory":{"enabled":false}})).unwrap();
    exercise_switch(false, false, false);
}
