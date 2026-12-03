use std::path::Path;

use cpui::{Context, Offscreen};

use super::{live_tool_app, long_bash_app, skeleton_app};
use crate::{
    app::Piazza,
    skin,
    visual::{Preview, write_preview},
};

fn snap_1x(dir: &Path, name: &str, dark: bool, app: Piazza, click: Option<(f32, f32)>) {
    let (mut pv, mut ctx) = (Preview(app), Context::new(skin::theme(dark)));
    let mut target = Offscreen::new(1280.0, 820.0, 1.0).unwrap();
    for _ in 0..16 {
        std::thread::sleep(std::time::Duration::from_millis(16));
        ctx.frame(&mut target, &mut pv);
    }
    if let Some((x, y)) = click {
        (ctx.input.pointer, ctx.input.pressed) = (Some((x, y)), true);
        ctx.frame(&mut target, &mut pv);
        (ctx.input.pressed, ctx.input.released) = (false, true);
        ctx.frame(&mut target, &mut pv);
        ctx.input.released = false;
        for _ in 0..16 {
            std::thread::sleep(std::time::Duration::from_millis(16));
            ctx.frame(&mut target, &mut pv);
        }
    }
    let f = target.snapshot();
    write_preview(&dir.join(name), f.width, f.height, &f.pixels).unwrap();
}

#[test]
#[ignore]
fn capture_parity_previews() {
    let output = std::env::var("PIAZZA_NATIVE_PREVIEW").expect("preview output directory");
    let dir = Path::new(&output);
    for (name, dark, click) in [
        ("parity-tool-long-dark.ppm", true, None),
        ("parity-tool-long-light.ppm", false, None),
        ("parity-env-popover-dark.ppm", true, Some((1056.0, 23.0))),
        ("parity-open-popover-dark.ppm", true, Some((1029.0, 23.0))),
    ] {
        snap_1x(dir, name, dark, long_bash_app(), click);
    }
    let mut details = long_bash_app();
    details.chat.ui.expanded_tools.insert("w1".into());
    snap_1x(dir, "parity-tool-details-dark.ppm", true, details, None);
    snap_1x(
        dir,
        "parity-tool-active-dark.ppm",
        true,
        live_tool_app(),
        None,
    );
    for (name, dark) in [
        ("parity-skeleton-dark.ppm", true),
        ("parity-skeleton-light.ppm", false),
    ] {
        snap_1x(dir, name, dark, skeleton_app(), None);
    }
}
