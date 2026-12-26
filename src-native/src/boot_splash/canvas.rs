use std::f32::consts::{PI, TAU};

use cpui::{Color, Painter, Rect, Stroke};

use crate::{skin::Palette, skin_tokens::SyntaxColors};

/// Subtle engineering dot-grid with a calm radial pulse centered behind the emblem.
pub(super) fn paint_backdrop(p: &mut Painter<'_>, t: f32, palette: Palette, dark: bool) {
    let (w, h) = p.size();
    p.rect(Rect::new(0.0, 0.0, w, h), palette.canvas.alpha(1.0));
    let (cx, cy) = (w * 0.5, h * 0.5 - 24.0);
    let step = 28.0;
    let max_r = (w.min(h) * 0.44).clamp(160.0, 340.0);
    let dot_peak = if dark { 0.12 } else { 0.09 };
    let mut y = ((cy % step) - step).max(0.0);
    while y < h {
        let dy = y - cy;
        let mut x = ((cx % step) - step).max(0.0);
        while x < w {
            let dist = (x - cx).hypot(dy);
            if dist < max_r {
                let falloff = (1.0 - dist / max_r).powi(2);
                let wave = 0.55 + 0.45 * (dist * 0.032 - t * 2.1).sin();
                let a = dot_peak * falloff * wave;
                if a > 0.008 {
                    p.rounded(Rect::new(x - 1.0, y - 1.0, 2.0, 2.0), 1.0, palette.primary.alpha(a));
                }
            }
            x += step;
        }
        y += step;
    }
}

/// 112x112 vector emblem: orbital AST scan arcs + breathing `< >` brackets + living code bars.
pub(super) fn paint_emblem(
    p: &mut Painter<'_>,
    t: f32,
    palette: Palette,
    syntax: SyntaxColors,
    dark: bool,
) {
    let (w, h) = p.size();
    let (cx, cy) = (w * 0.5, h * 0.5);
    let outer_r = 46.0;
    let inner_r = 37.5;

    // Soft ambient halo behind emblem
    let halo_pulse = 0.78 + 0.22 * (t * 1.9).sin();
    let halo = palette
        .blue
        .mix(syntax.keyword, 0.35)
        .alpha((if dark { 0.11 } else { 0.07 }) * halo_pulse);
    p.rounded(Rect::new(cx - 42.0, cy - 42.0, 84.0, 84.0), 42.0, halo);

    // Hairline orbital track + 4 cardinal calibration ticks
    p.circle((cx, cy), outer_r, 1.1, palette.border_subtle);
    let ticks = [
        Stroke::Line(cx, cy - outer_r - 3.0, cx, cy - outer_r + 1.5),
        Stroke::Line(cx, cy + outer_r - 1.5, cx, cy + outer_r + 3.0),
        Stroke::Line(cx - outer_r - 3.0, cy, cx - outer_r + 1.5, cy),
        Stroke::Line(cx + outer_r - 1.5, cy, cx + outer_r + 3.0, cy),
    ];
    p.strokes(&ticks, 1.1, palette.border_strong.alpha(0.55));

    // Primary scanning arc with variable sweep length + leading orbital spark
    let head = t * 1.85 - PI * 0.5;
    let span = 0.85 + 0.55 * (t * 1.35).sin().abs();
    let tail = head - span;
    let arc_color = palette.primary.mix(palette.blue, if dark { 0.35 } else { 0.22 });
    p.strokes(
        &[Stroke::Arc(cx, cy, outer_r, tail, head)],
        1.9,
        arc_color.alpha(0.88),
    );
    let (hx, hy) = (cx + outer_r * head.cos(), cy + outer_r * head.sin());
    p.rounded(
        Rect::new(hx - 2.6, hy - 2.6, 5.2, 5.2),
        2.6,
        palette.blue.alpha(0.95),
    );

    // Subtle counter-rotating inner arc
    let inner_head = -t * 1.15 + PI * 0.3;
    p.strokes(
        &[Stroke::Arc(cx, cy, inner_r, inner_head - 0.95, inner_head)],
        1.15,
        syntax.keyword.alpha(if dark { 0.48 } else { 0.38 }),
    );

    // Breathing `<` and `>` code brackets
    let spread = 1.4 * (t * 2.2).sin();
    let (lx, rx) = (cx - 21.0 - spread, cx + 21.0 + spread);
    let brackets = [
        Stroke::Line(lx + 6.5, cy - 10.5, lx, cy),
        Stroke::Line(lx, cy, lx + 6.5, cy + 10.5),
        Stroke::Line(rx - 6.5, cy - 10.5, rx, cy),
        Stroke::Line(rx, cy, rx - 6.5, cy + 10.5),
    ];
    p.strokes(&brackets, 2.1, palette.primary.alpha(0.9));

    // Living 3-line code synthesis bars + blinking terminal caret
    paint_code_lines(p, cx, cy, t, palette, syntax);
}

fn paint_code_lines(
    p: &mut Painter<'_>,
    cx: f32,
    cy: f32,
    t: f32,
    palette: Palette,
    syntax: SyntaxColors,
) {
    let x0 = cx - 9.5;
    let wave = |phase: f32| 0.5 + 0.5 * (t * 2.6 - phase).sin();
    let rows: [(f32, f32, f32, Color, Color); 2] = [
        (
            cy - 7.5,
            5.5 + 3.0 * wave(0.0),
            7.0 + 4.0 * wave(0.7),
            syntax.keyword,
            palette.primary.alpha(0.78),
        ),
        (
            cy - 1.0,
            7.5 + 4.0 * wave(1.4),
            5.0 + 3.5 * wave(2.1),
            syntax.name,
            syntax.string,
        ),
    ];
    for (y, w1, w2, c1, c2) in rows {
        p.rounded(Rect::new(x0, y, w1, 2.8), 1.4, c1.alpha(0.9));
        p.rounded(Rect::new(x0 + w1 + 2.6, y, w2, 2.8), 1.4, c2.alpha(0.82));
    }
    let w3 = 6.0 + 5.0 * wave(2.8);
    let y3 = cy + 5.5;
    p.rounded(Rect::new(x0, y3, w3, 2.8), 1.4, syntax.variable.alpha(0.88));
    let caret_a = 0.25 + 0.75 * (0.5 + 0.5 * (t * TAU * 0.95).sin());
    p.rounded(
        Rect::new(x0 + w3 + 2.5, y3 - 0.8, 2.4, 4.4),
        1.0,
        palette.blue.alpha(caret_a),
    );
}

/// 188x3 indeterminate sweeping progress track.
pub(super) fn paint_progress(p: &mut Painter<'_>, t: f32, palette: Palette) {
    let (w, h) = p.size();
    let r = h * 0.5;
    p.rounded(Rect::new(0.0, 0.0, w, h), r, palette.border_subtle);
    let cycle = (t * 0.62) % 1.0;
    let eased = 0.5 - 0.5 * (cycle * PI).cos();
    let bar_w = w * (0.24 + 0.16 * (cycle * PI).sin());
    let start = (eased * (w + bar_w) - bar_w).clamp(0.0, w);
    let end = (eased * (w + bar_w)).clamp(0.0, w);
    if end > start + 0.5 {
        p.rounded(
            Rect::new(start, 0.0, end - start, h),
            r,
            palette.primary.mix(palette.blue, 0.35).alpha(0.85),
        );
    }
}
