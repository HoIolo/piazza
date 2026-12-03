use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use cpui::{Bitmap, Color, Ui};

use crate::skin;

const RED_PANDA: &[u8] = include_bytes!("../../src/shared/assets/piazza-red-panda.png");

pub fn small(ui: &mut Ui<'_>) {
    let dark = ui.theme().is_dark();
    let phys = (20.0 * ui.scale()).round().clamp(20.0, 96.0) as u32;
    if let Some(bmp) = avatar_bitmap(dark, phys) {
        ui.image(&bmp).size(20.0, 20.0).passive();
    }
}

fn source_bitmap() -> Option<&'static Bitmap> {
    static SRC: OnceLock<Option<Bitmap>> = OnceLock::new();
    SRC.get_or_init(|| Bitmap::from_png(RED_PANDA).ok())
        .as_ref()
}

fn avatar_bitmap(dark: bool, out_size: u32) -> Option<Bitmap> {
    static CACHE: OnceLock<Mutex<HashMap<(bool, u32), Bitmap>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = cache.lock().ok()?;
    if let Some(bmp) = map.get(&(dark, out_size)) {
        return Some(bmp.clone());
    }
    let bmp = build_avatar(dark, out_size)?;
    map.insert((dark, out_size), bmp.clone());
    Some(bmp)
}

fn build_avatar(dark: bool, out_size: u32) -> Option<Bitmap> {
    let src = source_bitmap()?;
    let (sw, sh) = src.size();
    let src_px = src.rgba();
    let colors = skin::palette(dark);
    let bg = to_rgb(colors.agent_honey);
    let ring = to_rgb(colors.border);
    let ring_a = colors.border.a;
    let half = out_size as f32 * 0.5;
    let ring_w = (out_size as f32 / 20.0).max(1.0);
    let mut buf = vec![0u8; (out_size * out_size * 4) as usize];
    for y in 0..out_size {
        for x in 0..out_size {
            let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
            let dist = (dx * dx + dy * dy).sqrt();
            let cov = (half - dist).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let (mut r, mut g, mut b) = sample_supersampled(src_px, sw, sh, bg, x, y, out_size);
            if dist > half - ring_w {
                let ra = ring_a * ((dist - (half - ring_w)).clamp(0.0, 1.0));
                r = r * (1.0 - ra) + ring.0 * ra;
                g = g * (1.0 - ra) + ring.1 * ra;
                b = b * (1.0 - ra) + ring.2 * ra;
            }
            let out = ((y * out_size + x) * 4) as usize;
            buf[out] = r.round().clamp(0.0, 255.0) as u8;
            buf[out + 1] = g.round().clamp(0.0, 255.0) as u8;
            buf[out + 2] = b.round().clamp(0.0, 255.0) as u8;
            buf[out + 3] = (cov * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    Bitmap::from_rgba(out_size, out_size, buf)
}

fn sample_supersampled(
    px: &[u8],
    sw: u32,
    sh: u32,
    bg: (f32, f32, f32),
    x: u32,
    y: u32,
    out_size: u32,
) -> (f32, f32, f32) {
    let (mut sr, mut sg, mut sb) = (0.0, 0.0, 0.0);
    for sy_sub in 0..4 {
        for sx_sub in 0..4 {
            let u = (x as f32 + (sx_sub as f32 + 0.5) * 0.25) / out_size as f32;
            let v = (y as f32 + (sy_sub as f32 + 0.5) * 0.25) / out_size as f32;
            let su = 0.56 + (u + 0.07 - 0.56) / 1.7;
            let sv = 0.27 + (v - 0.10 - 0.27) / 1.7;
            let (mut r, mut g, mut b) = bg;
            if (0.0..1.0).contains(&su) && (0.0..1.0).contains(&sv) {
                let (pr, pg, pb, pa) = bilinear(px, sw, sh, su, sv);
                r = r * (1.0 - pa) + pr * pa;
                g = g * (1.0 - pa) + pg * pa;
                b = b * (1.0 - pa) + pb * pa;
            }
            sr += r;
            sg += g;
            sb += b;
        }
    }
    (sr / 16.0, sg / 16.0, sb / 16.0)
}

fn bilinear(px: &[u8], sw: u32, sh: u32, u: f32, v: f32) -> (f32, f32, f32, f32) {
    let fx = (u * (sw - 1) as f32).clamp(0.0, (sw - 1) as f32);
    let fy = (v * (sh - 1) as f32).clamp(0.0, (sh - 1) as f32);
    let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(sw - 1), (y0 + 1).min(sh - 1));
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let at = |x: u32, y: u32| {
        let i = ((y * sw + x) * 4) as usize;
        (
            px[i] as f32,
            px[i + 1] as f32,
            px[i + 2] as f32,
            px[i + 3] as f32 / 255.0,
        )
    };
    let (c00, c10, c01, c11) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let r = mix(mix(c00.0, c10.0, tx), mix(c01.0, c11.0, tx), ty);
    let g = mix(mix(c00.1, c10.1, tx), mix(c01.1, c11.1, tx), ty);
    let b = mix(mix(c00.2, c10.2, tx), mix(c01.2, c11.2, tx), ty);
    let a = mix(mix(c00.3, c10.3, tx), mix(c01.3, c11.3, tx), ty);
    (r, g, b, a)
}

fn to_rgb(c: Color) -> (f32, f32, f32) {
    (c.r * 255.0, c.g * 255.0, c.b * 255.0)
}
