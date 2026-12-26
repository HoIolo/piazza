use cpui::{App, Context, Offscreen, Theme, Ui};

use super::BootSplash;
use crate::skin;

struct SplashHarness {
    splash: BootSplash,
    projects_loading: bool,
    projects_empty: bool,
    connecting: bool,
    ready: bool,
    cwd: String,
}

impl App for SplashHarness {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.splash.render(
            ui,
            self.projects_loading,
            self.projects_empty,
            self.connecting,
            self.ready,
            &self.cwd,
        );
    }
}

#[test]
fn boot_splash_stays_active_through_scan_and_connect_then_latches_off() {
    let mut splash = BootSplash::default();
    assert!(splash.active(true, false, false, false));
    assert!(splash.active(false, false, true, false));
    assert!(!splash.active(false, false, false, true));
    // Subsequent session switches / reconnects must not re-show the full-screen boot splash.
    assert!(!splash.active(false, false, true, false));
}

#[test]
fn boot_splash_skips_when_already_connected_on_first_frame() {
    let mut splash = BootSplash::default();
    assert!(!splash.active(false, false, false, true));
    assert!(!splash.ever_shown);
}

#[test]
fn boot_splash_renders_cleanly_in_light_dark_and_reduced_motion() {
    for (dark, motion) in [(false, 1.0), (true, 1.0), (true, 0.0)] {
        let mut harness = SplashHarness {
            splash: BootSplash::default(),
            projects_loading: false,
            projects_empty: false,
            connecting: true,
            ready: false,
            cwd: "/workspace/piazza".into(),
        };
        let mut ctx = Context::new(Theme {
            motion,
            ..skin::theme(dark)
        });
        let mut target = Offscreen::new(1000.0, 680.0, 1.0).unwrap();
        let out = ctx.frame(&mut target, &mut harness);
        assert!(out.drawn);
        assert_eq!(out.repaint, motion > 0.0);

        // Transition to ready: reduced motion stops repainting immediately.
        harness.connecting = false;
        harness.ready = true;
        let out = ctx.frame(&mut target, &mut harness);
        assert!(out.drawn);
        if motion == 0.0 {
            assert!(!out.repaint);
        }
    }
}

#[test]
fn boot_splash_backdrop_is_fully_opaque_even_under_glass() {
    struct GlassSplash {
        splash: BootSplash,
    }
    impl App for GlassSplash {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            // Paint a bright high-contrast block underneath to prove nothing bleeds through.
            ui.canvas(400.0, 300.0).paint(|p| {
                p.rect(cpui::Rect::new(0.0, 0.0, 400.0, 300.0), cpui::Color::hex(0xff0000));
            });
            self.splash.render(ui, true, false, false, false, "/workspace/piazza");
        }
    }

    let prev = skin::palette(false).glass_active;
    skin::set_backdrop_active(true);
    let mut app = GlassSplash {
        splash: BootSplash::default(),
    };
    let mut ctx = Context::new(Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(400.0, 300.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut app);
    ctx.frame(&mut target, &mut app);
    let snap = target.snapshot();
    // Top-left corner pixel (away from center dot grid) must be 100% opaque solid canvas, not red.
    let pixel = snap.pixels[10 * snap.width as usize + 10];
    let alpha = (pixel >> 24) & 0xff;
    let r = (pixel >> 16) & 0xff;
    let g = (pixel >> 8) & 0xff;
    let b = pixel & 0xff;
    skin::set_backdrop_active(prev);
    assert_eq!(alpha, 0xff, "boot splash must remain 100% opaque under glass");
    assert!(
        r.abs_diff(g) < 12 && g.abs_diff(b) < 12,
        "underlying red content bled through boot splash: rgba=({r},{g},{b},{alpha})"
    );
}

#[cfg(target_os = "windows")]
#[test]
#[ignore = "captures boot splash previews into PIAZZA_NATIVE_PREVIEW"]
fn capture_boot_splash_previews() {
    let dir = std::path::PathBuf::from(std::env::var("PIAZZA_NATIVE_PREVIEW").unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    for (name, dark) in [("boot-light.png", false), ("boot-dark.png", true)] {
        let mut harness = SplashHarness {
            splash: BootSplash::default(),
            projects_loading: false,
            projects_empty: false,
            connecting: true,
            ready: false,
            cwd: "/workspace/piazza".into(),
        };
        let mut ctx = Context::new(Theme {
            motion: 0.0,
            ..skin::theme(dark)
        });
        let mut target = Offscreen::new(960.0, 620.0, 2.0).unwrap();
        ctx.frame(&mut target, &mut harness);
        ctx.frame(&mut target, &mut harness);
        let snap = target.snapshot();
        let file = std::fs::File::create(dir.join(name)).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), snap.width, snap.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        let mut rgba = Vec::with_capacity(snap.pixels.len() * 4);
        for p in &snap.pixels {
            let [a, r, g, b] = p.to_be_bytes();
            rgba.extend_from_slice(&[r, g, b, a]);
        }
        w.write_image_data(&rgba).unwrap();
    }
}
