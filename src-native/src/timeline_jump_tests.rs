use super::*;
use cpui::{App, Context, Offscreen};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Pane {
    working: bool,
    jumped: bool,
    away: bool,
}

impl App for Pane {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let (_, scroll) = ui.scroll().w(320.0).h(240.0).children_with_response(|ui| {
            ui.column().w_fill().h(800.0).children(|_| {});
        });
        let rect = ui.scroll_rect(&scroll);
        self.jumped |= render_jump_button(ui, rect, &scroll, self.working);
        self.away = ui.is_scrolled_up_by(&scroll, 96.0);
    }
}

#[test]
fn wave_peaks_in_reading_order() {
    for i in 0..3 {
        let peak = 0.25 + i as f32 / 6.0;
        for j in 0..3 {
            assert_eq!(dot_lift(peak, j) > 0.99, i == j);
        }
    }
}

#[test]
fn dots_animate_only_when_busy_and_visible_and_click_still_jumps() {
    for reduced in [false, true] {
        let mut pane = Pane {
            working: true,
            ..Pane::default()
        };
        let mut theme = skin::theme(false);
        if reduced {
            theme.motion = 0.0;
        }
        let mut ctx = Context::new(theme);
        let mut target = Offscreen::new(320.0, 240.0, 2.0).unwrap();
        let start = Instant::now();
        let mut frame = |ctx: &mut Context, pane: &mut Pane, ms| {
            ctx.input.time = Some(start + Duration::from_millis(ms));
            ctx.frame(&mut target, pane);
            let f = target.snapshot();
            f.pixels.to_vec()
        };
        for i in 0..10 {
            frame(&mut ctx, &mut pane, i * 50);
        }
        assert!(pane.away);
        let a = frame(&mut ctx, &mut pane, 875);
        let b = frame(&mut ctx, &mut pane, 995);
        assert_eq!(a == b, reduced);
        pane.working = false;
        for i in 0..10 {
            frame(&mut ctx, &mut pane, 1000 + i * 50);
        }
        let arrow = frame(&mut ctx, &mut pane, 1500);
        assert!(b != arrow);
        assert!(arrow == frame(&mut ctx, &mut pane, 1650));
        pane.working = true;
        ctx.input.pointer = Some((160.0, 211.0));
        for i in 0..10 {
            frame(&mut ctx, &mut pane, 1700 + i * 50);
        }
        ctx.input.down = true;
        ctx.input.pressed = true;
        frame(&mut ctx, &mut pane, 2250);
        ctx.input.down = false;
        ctx.input.released = true;
        frame(&mut ctx, &mut pane, 2300);
        assert!(pane.jumped && !pane.away);
        for i in 0..10 {
            frame(&mut ctx, &mut pane, 2350 + i * 50);
        }
        let hidden = frame(&mut ctx, &mut pane, 2900);
        assert!(hidden == frame(&mut ctx, &mut pane, 3070));
    }
}
#[test]
#[ignore = "renders jump button animation frames in PIAZZA_NATIVE_PREVIEW"]
fn capture_jump_button() {
    let dir = std::path::PathBuf::from(std::env::var_os("PIAZZA_NATIVE_PREVIEW").unwrap());
    let mut pane = Pane::default();
    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(320.0, 240.0, 2.0).unwrap();
    let start = Instant::now();
    for frame in 0..180 {
        ctx.input.time = Some(start + Duration::from_millis(frame * 20));
        pane.working = (35..145).contains(&frame);
        ctx.frame(&mut target, &mut pane);
        if frame < 15 {
            continue;
        }
        let bitmap = target.snapshot();
        let pixels: Vec<u32> = bitmap
            .pixels
            .chunks_exact(640)
            .skip(370)
            .take(104)
            .flat_map(|row| row[240..400].iter().copied())
            .collect();
        crate::visual::write_preview(
            &dir.join(format!("jump-button-{frame}.ppm")),
            160,
            104,
            &pixels,
        )
        .unwrap();
    }
}
