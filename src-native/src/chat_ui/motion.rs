use std::hash::Hash;

use cpui::{Color, Ui};

use super::state::now_ms;
pub use crate::skin_motion::{ease, ease_out};

/// Continuous 2s left-to-right sweep progress (`-0.25..=1.25`) matching Codex `shimmer-sweep.css`.
pub fn sweep_pos(ui: &mut Ui<'_>) -> f32 {
    ui.request_repaint();
    let cycle = (now_ms() % 2000) as f32 / 2000.0;
    if cycle <= 0.52 {
        -0.25 + (cycle / 0.52) * 1.5
    } else {
        2.0
    }
}

/// Renders single-line text with a real left-to-right sweeping highlight wave at 60fps.
pub fn shimmer_text(ui: &mut Ui<'_>, text: &str, size: f32, base: Color, hi: Color) {
    let sweep = sweep_pos(ui);
    let chars: Vec<char> = text.chars().collect();
    let denom = chars.len().saturating_sub(1).max(1) as f32;
    ui.row().gap(0.0).items_center().children(|ui| {
        for (idx, ch) in chars.iter().enumerate() {
            let u = idx as f32 / denom;
            let d = (1.0 - ((u - sweep) / 0.30).abs()).clamp(0.0, 1.0);
            let k = d * d * (3.0 - 2.0 * d);
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            ui.text(s)
                .text_size(size)
                .text_color(base.mix(hi, k))
                .no_shrink();
        }
    });
}

/// 1.1s step-end streaming caret blink matching `Markdown.module.css`.
pub fn caret_visible(ui: &mut Ui<'_>) -> bool {
    ui.request_repaint();
    (now_ms() % 1100) < 550
}

/// Entrance motion (`rise-in`: opacity 0→1, translateY 6→0 over ~180ms).
pub fn rise_in<R>(ui: &mut Ui<'_>, key: impl Hash, f: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    let t = ui.animate_from(("rise", key), 0.0, 1.0, 1.15);
    if t >= 0.995 {
        f(ui)
    } else {
        ui.column()
            .w_fill()
            .opacity(t)
            .offset(0.0, 6.0 * (1.0 - t))
            .children(f)
    }
}

/// Stable FNV-1a hash for keying dynamic single-line transitions (e.g. `ThinkingBlock` preview).
pub fn hash_str(text: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
