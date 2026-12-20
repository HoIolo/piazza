use std::time::{Duration, Instant};

use cpui::{App, Context, Offscreen, Ui};

use super::{
    mascot,
    sprites::{Clip, Frames},
};
use crate::skin;

#[test]
fn all_mascot_strips_have_transparent_edges_and_return_to_rest() {
    let mut frames = Frames::default();
    let rest = frames.get(Clip::Rest, 0, 100).unwrap();
    for clip in [Clip::Idle, Clip::Wave, Clip::Hop] {
        for i in 0..clip.count() {
            let image = frames.get(clip, i, 100).unwrap();
            let alpha = |x: usize, y: usize| image.rgba()[(100 * y + x) * 4 + 3];
            for edge in 0..100 {
                assert_eq!(
                    [
                        alpha(0, edge),
                        alpha(99, edge),
                        alpha(edge, 0),
                        alpha(edge, 99)
                    ],
                    [0; 4],
                    "{clip:?} {i}"
                );
            }
            if i == 0 || i == clip.count() - 1 {
                assert!(image.rgba() == rest.rgba());
            }
        }
    }
}

struct Greeting(bool);

impl App for Greeting {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        mascot::show(ui, 100.0, self.0);
    }
}

#[test]
fn only_a_visible_moving_mascot_schedules_frames() {
    let mut theme = skin::theme(false);
    theme.motion = 0.18;
    let mut ctx = Context::new(theme);
    let mut target = Offscreen::new(100.0, 100.0, 1.0).unwrap();
    let start = Instant::now();
    let mut app = Greeting(true);
    ctx.input.time = Some(start);
    let output = ctx.frame(&mut target, &mut app);
    let still = target.snapshot().pixels.to_vec();
    let next = output.wake.unwrap();
    assert!(next > start + Duration::from_secs(2));
    assert!(!output.repaint);
    ctx.input.time = Some(next);
    let first = ctx.frame(&mut target, &mut app);
    assert!(!first.repaint);
    assert!(first.wake.unwrap() > next);
    ctx.input.time = Some(next + Duration::from_millis(320));
    ctx.frame(&mut target, &mut app);
    assert!(still != target.snapshot().pixels);
    app.0 = false;
    assert!(ctx.frame(&mut target, &mut app).wake.is_none());
    app.0 = true;
    theme.motion = 0.0;
    let mut reduced = Context::new(theme);
    reduced.input.pointer = Some((50.0, 50.0));
    assert!(reduced.frame(&mut target, &mut app).wake.is_none());
    assert!(still == target.snapshot().pixels);
}

#[test]
#[ignore = "renders the real welcome screen in PIAZZA_NATIVE_PREVIEW"]
fn capture_welcome() {
    use crate::{visual::Preview, visual_fixture::fixture};
    let out = std::path::PathBuf::from(std::env::var_os("PIAZZA_NATIVE_PREVIEW").unwrap());
    for (name, dark, scale) in [("light", false, 1.0), ("dark", true, 1.25)] {
        let mut app = Preview(fixture(false));
        app.0.cwd = "Desktop".into();
        let mut theme = skin::theme(dark);
        theme.motion = 0.18;
        let mut ctx = Context::new(theme);
        let mut target = Offscreen::new(1200.0, 820.0, scale).unwrap();
        let start = Instant::now();
        for i in 0..10 {
            ctx.input.time = Some(start + Duration::from_millis(i * 40));
            ctx.frame(&mut target, &mut app);
        }
        let tree = ctx.accessibility();
        let (_, button) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label() == Some(mascot::LABEL))
            .unwrap();
        let b = button.bounds().unwrap();
        ctx.input.pointer = Some((((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32));
        for (ms, label) in [
            (400, "rest"),
            (870, "wave"),
            (1740, ""),
            (1780, ""),
            (1820, ""),
            (2220, "hop"),
        ] {
            ctx.input.time = Some(start + Duration::from_millis(ms));
            ctx.input.down = ms == 1780;
            ctx.input.pressed = ms == 1780;
            ctx.input.released = ms == 1820;
            ctx.frame(&mut target, &mut app);
            if !label.is_empty() {
                save(&target, out.join(format!("{name}-{label}.png")));
            }
        }
        assert!(app.0.chat.draft.is_empty());
    }
}

pub(super) fn save(target: &Offscreen, path: std::path::PathBuf) {
    let f = target.snapshot();
    let file = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), f.width, f.height);
    enc.set_color(png::ColorType::Rgb);
    let mut rgb = Vec::with_capacity(f.pixels.len() * 3);
    for px in &f.pixels {
        rgb.extend_from_slice(&px.to_be_bytes()[1..]);
    }
    enc.write_header().unwrap().write_image_data(&rgb).unwrap();
}
