use std::{path::Path, thread::sleep, time::Duration};

use cpui::{Context, Offscreen};

use crate::{
    skin,
    visual::{Preview, write_preview},
    visual_fixture::fixture,
};

fn click(ctx: &mut Context, target: &mut Offscreen, app: &mut Preview, pos: (f32, f32)) {
    ctx.input.pointer = Some(pos);
    ctx.frame(target, app);
    ctx.input.pressed = true;
    ctx.input.down = true;
    ctx.frame(target, app);
    ctx.input.pressed = false;
    ctx.input.down = false;
    ctx.input.released = true;
    ctx.frame(target, app);
    ctx.input.released = false;
}

pub fn capture_interactions(dir: &Path) {
    capture_session_menu(dir);
    capture_hover_marquee(dir);
    capture_composer_picker(dir);
}

fn capture_composer_picker(dir: &Path) {
    let mut base = fixture(false);
    base.project_trust = "always".into();
    let mut app = Preview(base);
    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(1280.0, 800.0, 1.5).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    // Click ModelPicker trigger near bottom-right of centered composer (x ~ 1050, y ~ 748).
    click(&mut ctx, &mut target, &mut app, (1055.0, 748.0));
    for _ in 0..16 {
        sleep(Duration::from_millis(16));
        ctx.frame(&mut target, &mut app);
    }
    let frame = target.snapshot();
    write_preview(
        &dir.join("light-model-picker.ppm"),
        frame.width,
        frame.height,
        &frame.pixels,
    )
    .unwrap();
}

fn capture_session_menu(dir: &Path) {
    let mut app = Preview(fixture(true));
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(1280.0, 800.0, 1.5).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    // Hover first session row ("按 provider 分组模型", y ~ 262), then click its "..." button (x ~ 251).
    ctx.input.pointer = Some((120.0, 262.0));
    for _ in 0..2 {
        ctx.frame(&mut target, &mut app);
    }
    click(&mut ctx, &mut target, &mut app, (251.0, 262.0));
    for _ in 0..16 {
        sleep(Duration::from_millis(16));
        ctx.frame(&mut target, &mut app);
    }
    assert!(
        app.0.sidebar.open_menu.is_some(),
        "clicking center of ... must open session popover"
    );
    let frame = target.snapshot();
    write_preview(
        &dir.join("dark-sidebar-menu.ppm"),
        frame.width,
        frame.height,
        &frame.pixels,
    )
    .unwrap();
}

fn capture_hover_marquee(dir: &Path) {
    let mut app = Preview(fixture(true));
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(1280.0, 800.0, 1.5).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    // Hover long session under Desktop ("当前桌面有点乱，给我一个整理方案，按文件类型自动归档", y ~ 488).
    ctx.input.pointer = Some((120.0, 488.0));
    for _ in 0..2 {
        ctx.frame(&mut target, &mut app);
    }
    for _ in 0..45 {
        sleep(Duration::from_millis(16));
        ctx.frame(&mut target, &mut app);
    }
    assert!(
        app.0.sidebar.marquee.max_offset() > 5.0,
        "hovered long session title must scroll horizontally, got offset={}",
        app.0.sidebar.marquee.max_offset()
    );
    let frame = target.snapshot();
    write_preview(
        &dir.join("dark-marquee.ppm"),
        frame.width,
        frame.height,
        &frame.pixels,
    )
    .unwrap();
}

#[test]
fn sidebar_collapse_and_menu_interactions() {
    let mut app = Preview(fixture(true));
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(1280.0, 800.0, 1.0).unwrap();
    for _ in 0..2 {
        ctx.frame(&mut target, &mut app);
    }
    assert!((app.0.sidebar.width - 275.0).abs() < 1.0);
    // 1) Hover first session row & click exact center of "..." button.
    ctx.input.pointer = Some((120.0, 262.0));
    ctx.frame(&mut target, &mut app);
    ctx.frame(&mut target, &mut app);
    click(&mut ctx, &mut target, &mut app, (251.0, 262.0));
    assert!(
        app.0.sidebar.open_menu.is_some(),
        "clicking center of ... must open session menu"
    );
    // Clicking outside closes the menu cleanly.
    click(&mut ctx, &mut target, &mut app, (600.0, 400.0));
    ctx.frame(&mut target, &mut app);
    assert!(app.0.sidebar.open_menu.is_none());
    // 2) Click exact center of PanelLeft collapse button -> finishes within ~350ms.
    click(&mut ctx, &mut target, &mut app, (253.0, 23.0));
    assert!(
        !app.0.sidebar.open,
        "clicking center of PanelLeft must toggle sidebar"
    );
    for _ in 0..24 {
        sleep(Duration::from_millis(16));
        ctx.frame(&mut target, &mut app);
    }
    assert!(
        app.0.sidebar.width < 1.0,
        "sidebar collapse took too long: width={}",
        app.0.sidebar.width
    );
}
