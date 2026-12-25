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
fn top_fade_is_opaque_at_edge_and_monotonic_without_banding() {
    struct FadePane;
    impl App for FadePane {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let (_, scroll) = ui
                .scroll()
                .w(240.0)
                .h(180.0)
                .children_with_response(|ui| {
                    ui.column()
                        .w_fill()
                        .h(600.0)
                        .bg(Color::hex(0x111111))
                        .children(|_| {});
                });
            ui.scroll_to_offset(&scroll, 80.0);
            let rect = ui.scroll_rect(&scroll);
            render_top_fade(ui, rect, Color::hex(0xffffff), &scroll);
        }
    }
    let mut app = FadePane;
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(240.0, 180.0, 1.5).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    let snap = target.snapshot();
    let x = snap.width as usize / 2;
    let luma = |row: usize| -> u32 {
        let px = snap.pixels[row * snap.width as usize + x];
        (px >> 16) & 0xff
    };
    // Top cap (first 4 logical px = 6 physical px at 1.5x) must be fully opaque white.
    for row in 0..6 {
        assert_eq!(luma(row), 0xff, "top cap row {row} must be opaque canvas");
    }
    // Brightness across the entire fade (0..60 physical px) must be monotonically non-increasing
    // (no brighter scanline stripes caused by overlapping translucent bands).
    let mut prev = luma(0);
    for row in 1..60 {
        let cur = luma(row);
        assert!(
            cur <= prev,
            "banding detected at physical row {row}: luma increased from {prev} to {cur}"
        );
        prev = cur;
    }
    assert!(luma(62) < 0x20, "content below fade must remain clear");
}

#[test]
fn resting_jump_dots_have_uniform_mass_at_1x_scale() {
    struct DotsOnly;
    impl App for DotsOnly {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.row()
                .w(18.0)
                .h(18.0)
                .bg(Color::hex(0xffffff))
                .children(|ui| jump_glyph(ui, true, Color::hex(0x1a1c1f)));
        }
    }
    let mut app = DotsOnly;
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(18.0, 18.0, 1.0).unwrap();
    for _ in 0..2 {
        ctx.frame(&mut target, &mut app);
    }
    let snap = target.snapshot();
    let band_ink = |x0: usize, x1: usize| -> u32 {
        let mut total = 0u32;
        for y in 0..snap.height as usize {
            for x in x0..x1 {
                let r = (snap.pixels[y * snap.width as usize + x] >> 16) & 0xff;
                total += 255 - r;
            }
        }
        total
    };
    let d0 = band_ink(1, 7);
    let d1 = band_ink(6, 12);
    let d2 = band_ink(11, 17);
    assert!(d0 > 200, "dots must actually paint ink, got {d0}");
    assert_eq!(d0, d1, "left and center dot ink must match: {d0} vs {d1}");
    assert_eq!(d1, d2, "center and right dot ink must match: {d1} vs {d2}");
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
