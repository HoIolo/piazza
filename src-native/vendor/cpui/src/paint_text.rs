//! Banded text effects: localized highlight sweeps and misty translucent streaming reveals.

use cpui_render::{Color, Direction, Font, Frame, Rect};

use crate::element::TextFade;

fn smoothstep(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Physical-pixel-exact horizontal slice of `clip`, leaving zero overlap and zero gap between
/// adjacent `[px0, px1)` and `[px1, px2)` bands at any display scale.
fn pixel_band(clip: Rect, px0: i32, px1: i32, scale: f32) -> Option<Rect> {
    if px1 <= px0 {
        return None;
    }
    let left = (px0 as f32 + 0.25) / scale;
    let right = (px1 as f32 - 0.25) / scale;
    let band = Rect::new(left, clip.y, (right - left).max(0.0), clip.h).intersect(clip);
    (band.w > 0.0 && band.h > 0.0).then_some(band)
}

/// Paints a single-line sweep highlight with physical-pixel-exact clip boundaries.
pub(crate) fn paint_sweep(
    frame: &mut Frame<'_>,
    inner_x: f32,
    (center, width, tint): (f32, f32, Color),
    color: Color,
    clip: Rect,
    mut draw: impl FnMut(&mut Frame<'_>, Color, Rect),
) {
    let scale = frame.scale().max(1.0);
    let px_clip_l = (clip.x * scale).floor() as i32;
    let px_clip_r = (clip.right() * scale).ceil() as i32;
    let left = inner_x + center - width * 0.5;
    let step = width / 14.0;
    let mut prev = px_clip_l;
    for i in 0..=14 {
        let edge = (((left + i as f32 * step) * scale).round() as i32).clamp(px_clip_l, px_clip_r);
        if let Some(band) = pixel_band(clip, prev, edge, scale) {
            let fade = if i == 0 {
                0.0
            } else {
                smoothstep(1.0 - ((i as f32 - 7.5).abs() / 6.5).clamp(0.0, 1.0))
            };
            draw(frame, color.mix(tint, fade), band);
        }
        prev = edge;
    }
    if let Some(rest) = pixel_band(clip, prev, px_clip_r, scale) {
        draw(frame, color, rest);
    }
}

/// Paints one laid-out line with optional misty trailing fade and optional left-edge scroll veil.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_line_faded(
    frame: &mut Frame<'_>,
    face: Font,
    (x, baseline): (f32, f32),
    s: &str,
    dir: Direction,
    color: Color,
    clip: Rect,
    fade: TextFade,
    line_start_char: f32,
) {
    let line_chars = s.chars().count() as f32;
    if line_chars <= 0.0 || fade.tip <= line_start_char {
        return;
    }
    let line_end_char = line_start_char + line_chars;
    let has_tail = fade.solid < fade.tip && line_end_char > fade.solid;
    let has_left = fade.left_px > 0.5 && clip.w > 0.0;
    let has_right = fade.right_px > 0.5 && clip.w > 0.0;
    if !has_tail && !has_left && !has_right {
        frame.text_line(face, (x, baseline), s, dir, color, clip);
        return;
    }

    let line_w = frame.measure(face, s);
    let span = (fade.tip - fade.solid).max(0.001);
    let scale = frame.scale().max(1.0);
    let (solid_x, u_solid, tip_x, u_tip) = if !has_tail {
        (x + line_w + 2.0, 1.0, x + line_w + 2.0, 1.0)
    } else if dir.is_rtl() {
        let sx = if fade.solid <= line_start_char {
            x + line_w
        } else {
            x + char_x(frame, face, s, dir, fade.solid - line_start_char)
        };
        let us = if fade.solid <= line_start_char {
            ((fade.tip - line_start_char) / span).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let tx = if fade.tip >= line_end_char {
            x - 2.0
        } else {
            x + char_x(frame, face, s, dir, fade.tip - line_start_char)
        };
        let ut = if fade.tip >= line_end_char {
            ((fade.tip - line_end_char) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (sx, us, tx, ut)
    } else {
        let sx = if fade.solid <= line_start_char {
            x
        } else {
            x + char_x(frame, face, s, dir, fade.solid - line_start_char)
        };
        let us = if fade.solid <= line_start_char {
            ((fade.tip - line_start_char) / span).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let tx = if fade.tip >= line_end_char {
            x + line_w + 2.0
        } else {
            x + char_x(frame, face, s, dir, fade.tip - line_start_char)
        };
        let ut = if fade.tip >= line_end_char {
            ((fade.tip - line_end_char) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (sx, us, tx, ut)
    };

    let (draw_left, draw_right) = if dir.is_rtl() {
        (tip_x.max(x - 2.0).max(clip.x), (x + line_w + 2.0).min(clip.right()))
    } else {
        ((x - 2.0).max(clip.x), tip_x.min(clip.right()))
    };
    if draw_right <= draw_left {
        return;
    }

    let px_start = (draw_left * scale).floor() as i32;
    let px_end = (draw_right * scale).ceil() as i32;
    let px_left_end = if has_left {
        (((clip.x + fade.left_px) * scale).ceil() as i32).clamp(px_start, px_end)
    } else {
        px_start
    };
    let px_right_start = if has_right {
        (((clip.right() - fade.right_px) * scale).floor() as i32).clamp(px_start, px_end)
    } else {
        px_end
    };

    let eval_band = |bx: f32| -> f32 {
        let u_tail = if !has_tail {
            1.0
        } else if dir.is_rtl() {
            if bx >= solid_x {
                1.0
            } else {
                let p = ((solid_x - bx) / (solid_x - tip_x).max(0.001)).clamp(0.0, 1.0);
                u_solid + (u_tip - u_solid) * p
            }
        } else if bx <= solid_x {
            1.0
        } else {
            let p = ((bx - solid_x) / (tip_x - solid_x).max(0.001)).clamp(0.0, 1.0);
            u_solid + (u_tip - u_solid) * p
        };
        let u_left = if !has_left || bx >= clip.x + fade.left_px {
            1.0
        } else {
            ((bx - clip.x) / fade.left_px.max(0.001)).clamp(0.0, 1.0)
        };
        let u_right = if !has_right || bx <= clip.right() - fade.right_px {
            1.0
        } else {
            ((clip.right() - bx) / fade.right_px.max(0.001)).clamp(0.0, 1.0)
        };
        smoothstep(u_tail) * smoothstep(u_left) * smoothstep(u_right)
    };

    let draw_gradient = |frame: &mut Frame<'_>, a_px: i32, b_px: i32| {
        if b_px <= a_px {
            return;
        }
        let total = b_px - a_px;
        let step_px = ((2.5 * scale).round() as i32).max(1).max((total + 39) / 40);
        let mut p = a_px;
        while p < b_px {
            let next = (p + step_px).min(b_px);
            if let Some(band) = pixel_band(clip, p, next, scale) {
                let bx = ((p + next) as f32 * 0.5) / scale;
                let alpha = eval_band(bx);
                if alpha > 0.004 {
                    frame.text_line(
                        face,
                        (x, baseline),
                        s,
                        dir,
                        color.alpha(color.a * alpha),
                        band,
                    );
                }
            }
            p = next;
        }
    };

    if dir.is_rtl() {
        let px_solid_start = if has_tail {
            ((solid_x * scale).round() as i32).clamp(px_start, px_end)
        } else {
            px_start
        };
        let solid_a = px_solid_start.max(px_left_end);
        let solid_b = px_right_start.min(px_end);
        draw_gradient(frame, px_start, solid_a.min(px_end));
        if let Some(band) = pixel_band(clip, solid_a, solid_b, scale) {
            frame.text_line(face, (x, baseline), s, dir, color, band);
        }
        draw_gradient(frame, solid_b.max(solid_a), px_end);
    } else {
        let px_solid_end = if has_tail {
            ((solid_x * scale).round() as i32).clamp(px_start, px_end)
        } else {
            px_end
        };
        let solid_a = px_left_end.max(px_start);
        let solid_b = px_solid_end.min(px_right_start).min(px_end);
        draw_gradient(frame, px_start, solid_a.min(px_end));
        if let Some(band) = pixel_band(clip, solid_a, solid_b, scale) {
            frame.text_line(face, (x, baseline), s, dir, color, band);
        }
        draw_gradient(frame, solid_b.max(solid_a), px_end);
    }
}

fn char_x(frame: &mut Frame<'_>, face: Font, s: &str, dir: Direction, local_char: f32) -> f32 {
    if local_char <= 0.0 {
        return if dir.is_rtl() {
            frame.measure(face, s)
        } else {
            0.0
        };
    }
    let whole = local_char.floor() as usize;
    let frac = local_char - whole as f32;
    let mut iter = s.char_indices();
    let Some((b0, ch)) = iter.nth(whole) else {
        return if dir.is_rtl() {
            0.0
        } else {
            frame.measure(face, s)
        };
    };
    let x0 = frame.caret_x(face, s, dir, b0);
    if frac <= 0.001 {
        return x0;
    }
    let b1 = b0 + ch.len_utf8();
    let x1 = frame.caret_x(face, s, dir, b1);
    x0 + (x1 - x0) * frac
}
