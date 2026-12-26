#[cfg(test)]
use cpui::Place;
use cpui::{Color, CursorIcon, IconName, Rect, Response, Ui};

use crate::skin;

pub const FADE_H: f32 = 40.0;
const TOP_FADE_H: f32 = 40.0;
const FADE_SOLID_CAP: f32 = 4.0;

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn top_fade_alpha(ui: &mut Ui<'_>, scroll_resp: &Response) -> f32 {
    let offset = ui.scroll_metrics(scroll_resp).map_or(0.0, |(o, _, _)| o);
    let target = (offset / 24.0).clamp(0.0, 1.0);
    ui.animate("chat-top-fade", target)
}

fn paint_top_fade_canvas(ui: &mut Ui<'_>, w: f32, bg: Color, alpha: f32) {
    let rad = (skin::layout().surface - 1.0).max(0.0);
    let rows = TOP_FADE_H as usize;
    let fade_span = (TOP_FADE_H - FADE_SOLID_CAP).max(1.0);
    ui.canvas(w, TOP_FADE_H).passive().paint(move |p| {
        for i in 0..rows {
            let y = i as f32;
            let dx = if y < rad {
                let dy = rad - y;
                (rad - (rad * rad - dy * dy).max(0.0).sqrt()).ceil()
            } else {
                0.0
            };
            let strip_w = (w - dx * 2.0).max(0.0);
            if strip_w <= 0.0 {
                continue;
            }
            let curve = if y < FADE_SOLID_CAP {
                1.0
            } else {
                let u = 1.0 - (y - FADE_SOLID_CAP + 0.5) / fade_span;
                smoothstep(u)
            };
            p.rect(Rect::new(dx, y, strip_w, 1.0), bg.alpha(curve * alpha));
        }
    });
}

fn paint_bottom_fade_canvas(ui: &mut Ui<'_>, w: f32, bg: Color) {
    let rows = FADE_H as usize;
    let fade_span = (FADE_H - FADE_SOLID_CAP).max(1.0);
    ui.canvas(w, FADE_H).passive().paint(move |p| {
        for i in 0..rows {
            let y = i as f32;
            let curve = if y >= fade_span {
                1.0
            } else {
                smoothstep((y + 0.5) / fade_span)
            };
            p.rect(Rect::new(0.0, y, w, 1.0), bg.alpha(curve));
        }
    });
}

/// Layer-0 top gradient fade rendered inside the timeline `ui.stack()` so floating popovers
/// opened from the topbar or sidebar always paint cleanly above it.
pub fn render_top_fade_in_stack(ui: &mut Ui<'_>, width: f32, bg: Color, scroll_resp: &Response) {
    let alpha = top_fade_alpha(ui, scroll_resp);
    let w = (width - 2.0).max(0.0);
    if alpha <= 0.01 || w <= 0.0 {
        return;
    }
    ui.row()
        .w(w)
        .h(TOP_FADE_H)
        .self_start()
        .justify_self_center()
        .children(|ui| paint_top_fade_canvas(ui, w, bg, alpha));
}

/// Layer-0 40px bottom gradient fade rendered inside the timeline `ui.stack()`.
pub fn render_bottom_fade_in_stack(ui: &mut Ui<'_>, width: f32, bg: Color) {
    let w = (width - 2.0).max(0.0);
    if w <= 0.0 {
        return;
    }
    ui.row()
        .w(w)
        .h(FADE_H)
        .self_end()
        .justify_self_center()
        .children(|ui| paint_bottom_fade_canvas(ui, w, bg));
}

/// Standalone top gradient fade helper retained for isolated fade unit tests.
#[cfg(test)]
pub fn render_top_fade(ui: &mut Ui<'_>, r: Rect, bg: Color, scroll_resp: &Response) {
    let alpha = top_fade_alpha(ui, scroll_resp);
    let w = (r.w - 2.0).max(0.0);
    if alpha <= 0.01 || w <= 0.0 {
        return;
    }
    ui.passive_overlay(Place::Exact(r.x + 1.0, r.y))
        .children(|ui| paint_top_fade_canvas(ui, w, bg, alpha));
}

/// Layer-0 34×34 circular jump-to-bottom button centered 12px above the bottom of the scroll stack.
pub fn render_jump_button_in_stack(
    ui: &mut Ui<'_>,
    scroll_resp: &Response,
    working: bool,
    suppress: bool,
) -> bool {
    let shown = !suppress && ui.is_scrolled_up_by(scroll_resp, 96.0);
    let alpha = ui.animate("chat-jump-button", f32::from(shown));
    if alpha <= 0.0 {
        return false;
    }
    let colors = skin::palette(ui.theme().is_dark());
    let btn = ui
        .row()
        .pb(12.0)
        .self_end()
        .justify_self_center()
        .children(|ui| {
            let (_, btn) = ui
                .row()
                .size(34.0, 34.0)
                .center()
                .opacity(alpha)
                .disabled(!shown)
                .as_button("回到底部", None)
                .rounded(17.0)
                .bg(colors.surface)
                .border(1, colors.border)
                .shadow(5, 2, Color::hex(0x000000).alpha(0.08))
                .hover(|s| s.bg(colors.hover))
                .children_with_response(|ui| jump_glyph(ui, working, colors.primary));
            btn
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if btn.clicked() {
        ui.scroll_to_bottom(scroll_resp);
    }
    btn.clicked()
}

/// Exact React `JumpToBottom`: 34×34 circular button centered 12px above bottom of scroll area.
#[cfg(test)]
pub fn render_jump_button(ui: &mut Ui<'_>, r: Rect, scroll_resp: &Response, working: bool) -> bool {
    render_jump_button_with(ui, r, scroll_resp, working, false)
}

#[cfg(test)]
pub fn render_jump_button_with(
    ui: &mut Ui<'_>,
    r: Rect,
    scroll_resp: &Response,
    working: bool,
    suppress: bool,
) -> bool {
    let shown = !suppress && ui.is_scrolled_up_by(scroll_resp, 96.0);
    let alpha = ui.animate("chat-jump-button", f32::from(shown));
    if alpha <= 0.0 {
        return false;
    }
    let colors = skin::palette(ui.theme().is_dark());
    let (_, btn) = ui
        .overlay(Place::At(r.x + r.w * 0.5 - 17.0, r.y + r.h - 46.0))
        .size(34.0, 34.0)
        .center()
        .opacity(alpha)
        .disabled(!shown)
        .as_button("回到底部", None)
        .rounded(17.0)
        .bg(colors.surface)
        .border(1, colors.border)
        .shadow(5, 2, Color::hex(0x000000).alpha(0.08))
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| jump_glyph(ui, working, colors.primary));
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if btn.clicked() {
        ui.scroll_to_bottom(scroll_resp);
    }
    btn.clicked()
}

fn jump_glyph(ui: &mut Ui<'_>, working: bool, ink: Color) {
    let progress = ui.animate_curve(
        "jump-working",
        f32::from(working),
        1.0,
        crate::skin_motion::ease,
    );
    let moving = progress > 0.0 && ui.theme().motion > 0.0;
    let phase = if moving {
        ui.request_repaint();
        let period = crate::skin_tokens::token("dur-spin", false)
            .trim_end_matches('s')
            .parse::<f32>()
            .expect("spin duration");
        (ui.elapsed().as_secs_f32() / period).fract()
    } else {
        0.0
    };
    ui.canvas(18.0, 18.0).passive().paint(move |p| {
        if progress < 1.0 {
            p.icon(
                IconName::ArrowDown,
                Rect::new(0.0, 0.0, 18.0, 18.0),
                ink.alpha(1.0 - progress),
            );
        }
        if progress > 0.0 {
            for i in 0..3 {
                let lift = if moving { dot_lift(phase, i) } else { 0.0 };
                let x = 9.0 + (i as f32 - 1.0) * 5.0;
                let y = if moving { 9.5 - 1.8 * lift } else { 9.0 };
                let diameter = if moving { 2.6 + 0.5 * lift } else { 2.8 };
                let alpha = progress * if moving { 0.34 + 0.66 * lift } else { 0.65 };
                p.line((x, y), (x, y), diameter, ink.alpha(alpha));
            }
        }
    });
}

fn dot_lift(phase: f32, index: usize) -> f32 {
    let t = ((phase - index as f32 / 6.0) * 2.0).clamp(0.0, 1.0);
    (std::f32::consts::PI * t).sin().powi(2)
}

#[cfg(test)]
#[path = "timeline_jump_tests.rs"]
mod tests;
