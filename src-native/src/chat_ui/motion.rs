use std::hash::Hash;

use cpui::{Color, Font, Ui};

pub use crate::skin_motion::{ease, ease_out};
use crate::skin_tokens::token;

/// Computes the active `(center, spread)` highlight sweep window across `width` logical pixels,
/// travelling smoothly from completely off-left to completely off-right during the active 58% of
/// each `--dur-shimmer` cycle, then resting cleanly (`None`) for the remaining pause.
pub fn sweep_window(ui: &mut Ui<'_>, width: f32) -> Option<(f32, f32)> {
    if ui.theme().motion <= 0.0 || width <= 0.0 {
        return None;
    }
    let seconds: f32 = token("dur-shimmer", false)
        .trim_end_matches('s')
        .parse()
        .unwrap_or(2.0);
    ui.request_repaint();
    let phase = (ui.elapsed().as_secs_f32() / seconds).fract();
    if phase > 0.58 {
        return None;
    }
    let spread = (width * 0.50).max(52.0);
    let margin = spread * 0.55;
    let progress = phase / 0.58;
    let center = -margin + (width + margin * 2.0) * progress;
    Some((center, spread))
}

/// Renders single-line text with a smooth pixel-banded highlight sweep (preserving full shaping).
pub fn shimmer_text(ui: &mut Ui<'_>, text: &str, size: f32, base: Color, hi: Color) {
    let width = ui.text_width(Font::ui(size), text);
    let sweep = sweep_window(ui, width);
    let el = ui.text(text).text_size(size).text_color(base).no_shrink();
    if let Some((center, spread)) = sweep {
        el.text_sweep(center, spread, hi);
    }
}

/// Entrance motion (`rise-in`: opacity 0→1, translateY 6→0 over ~180ms).
/// Keeps a stable column wrapper once settled so descendant animation keys never reset mid-stream.
pub fn rise_in<R>(ui: &mut Ui<'_>, key: impl Hash, f: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    rise_in_when(ui, key, true, f)
}

/// Like [`rise_in`], but starts settled at `1.0` when `animate` is `false` (for example when
/// `send_flight` already animates the element's arrival) without shifting descendant keys.
pub fn rise_in_when<R>(
    ui: &mut Ui<'_>,
    key: impl Hash,
    animate: bool,
    f: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    let initial = if animate { 0.0 } else { 1.0 };
    let t = ui.animate_from(("rise", key), initial, 1.0, 1.15);
    let col = ui.column().w_fill();
    if t >= 0.995 {
        col.children(f)
    } else {
        col.opacity(t).offset(0.0, 6.0 * (1.0 - t)).children(f)
    }
}

/// Stable FNV-1a hash for keying dynamic single-line transitions (e.g. tool label refresh).
pub fn hash_str(text: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
