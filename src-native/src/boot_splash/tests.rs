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
