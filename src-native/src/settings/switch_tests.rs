use std::time::{Duration, Instant};

use cpui::{
    App, Color, Context, Offscreen, Ui,
    accesskit::{Role, Toggled},
};
use serde_json::{Value, json};

use super::{system_controls, visual};
use crate::skin;

const CONTROL: &str = "启用内置桌面控制";
const CURSOR: &str = "显示虚拟鼠标光标";

struct Card(Value);

impl App for Card {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let colors = skin::palette(ui.theme().is_dark());
        ui.column()
            .fill()
            .p(skin::layout().gutter)
            .bg(colors.canvas)
            .children(|ui| {
                system_controls::computer_use(ui, &mut self.0);
            });
    }
}

fn position(ctx: &mut Context, name: &str, on: bool, disabled: bool) -> (f32, f32) {
    let tree = ctx.accessibility();
    let (_, node) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::Switch && n.label() == Some(name))
        .unwrap();
    assert_eq!(node.toggled(), Some(Toggled::from(on)));
    assert_eq!(node.is_disabled(), disabled);
    let b = node.bounds().unwrap();
    // Sample the free end of the track, away from the white knob.
    (
        b.x0 as f32 + if on { 7.0 } else { 29.0 },
        ((b.y0 + b.y1) * 0.5) as f32,
    )
}

fn pixel(target: &Offscreen, (x, y): (f32, f32)) -> u32 {
    let frame = target.snapshot();
    frame.pixels[y as usize * frame.width as usize + x as usize] & 0xffffff
}

fn rgb(color: Color) -> u32 {
    [color.r, color.g, color.b]
        .into_iter()
        .fold(0, |v, channel| (v << 8) | (channel * 255.0).round() as u32)
}

#[test]
fn switches_show_full_accent_and_preserve_disabled_cursor_preference() {
    for (name, dark, custom) in [
        ("light", false, false),
        ("dark", true, false),
        ("custom", false, true),
    ] {
        let mut theme = skin::theme(dark);
        if custom {
            theme.switch_on = theme.success;
        }
        let active = rgb(theme.switch_on);
        let mut ctx = Context::new(theme);
        let mut target = Offscreen::new(920.0, 224.0, 1.0).unwrap();
        let mut app = Card(json!({}));
        let start = Instant::now();
        let mut click = None;
        for (i, (page, enabled, cursor, next)) in [
            ("on", true, true, CONTROL),
            ("disabled", false, true, CURSOR),
            ("blocked", false, true, CONTROL),
            ("restored", true, true, CURSOR),
            ("off", true, false, CONTROL),
            ("disabled-off", false, false, CONTROL),
        ]
        .into_iter()
        .enumerate()
        {
            for frame in 0..10 {
                ctx.input.time = Some(start + Duration::from_millis((i as u64 * 10 + frame) * 50));
                ctx.input.pointer = if frame < 3 { click } else { None };
                ctx.input.down = click.is_some() && frame == 1;
                ctx.input.pressed = ctx.input.down;
                ctx.input.released = click.is_some() && frame == 2;
                ctx.frame(&mut target, &mut app);
            }
            let parent = position(&mut ctx, CONTROL, enabled, false);
            let child = position(&mut ctx, CURSOR, cursor, !enabled);
            assert_eq!(pixel(&target, parent) == active, enabled);
            assert_eq!(pixel(&target, child) == active, enabled && cursor);
            if !enabled {
                assert_ne!(pixel(&target, child), pixel(&target, parent));
            }
            if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
                visual::save(&target, &format!("{name}-switch-{page}"));
            }
            click = Some(if next == CONTROL { parent } else { child });
        }
    }
}
