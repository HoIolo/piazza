use cpui::{Color, CursorIcon, IconName, Place, Rect, Response, Ui};

use crate::skin;

pub const FADE_H: f32 = 40.0;
const TOP_FADE_H: f32 = 36.0;

/// Passive top gradient fade (`pointer-events: none`) that eases in once content scrolls under the top edge.
pub fn render_top_fade(ui: &mut Ui<'_>, r: Rect, bg: Color, scroll_resp: &Response) {
    let offset = ui.scroll_metrics(scroll_resp).map_or(0.0, |(o, _, _)| o);
    let target = (offset / 24.0).clamp(0.0, 1.0);
    let alpha = ui.animate("chat-top-fade", target);
    let inset = skin::layout().surface;
    let w = (r.w - inset * 2.0).max(0.0);
    if alpha <= 0.01 || w <= 0.0 {
        return;
    }
    ui.passive_overlay(Place::Exact(r.x + inset, r.y + 1.0))
        .children(|ui| {
            ui.canvas(w, TOP_FADE_H).passive().paint(move |p| {
                let steps = 18usize;
                let sh = TOP_FADE_H / steps as f32;
                for i in 0..steps {
                    let t = 1.0 - (i as f32 + 0.5) / steps as f32;
                    p.rect(
                        Rect::new(0.0, i as f32 * sh, w, sh + 0.5),
                        bg.alpha(t * t * alpha),
                    );
                }
            });
        });
}

/// Passive 40px bottom gradient fade (`pointer-events: none`) matching React `MessageList`.
pub fn render_bottom_fade(ui: &mut Ui<'_>, r: Rect, bg: Color) {
    let w = (r.w - 2.0).max(0.0);
    if w <= 0.0 {
        return;
    }
    ui.passive_overlay(Place::Exact(r.x + 1.0, r.y + r.h - FADE_H))
        .children(|ui| {
            ui.canvas(w, FADE_H).passive().paint(move |p| {
                let steps = 20usize;
                let sh = FADE_H / steps as f32;
                for i in 0..steps {
                    let t = (i as f32 + 0.5) / steps as f32;
                    p.rect(Rect::new(0.0, i as f32 * sh, w, sh + 0.5), bg.alpha(t * t));
                }
            });
        });
}

/// Exact React `JumpToBottom`: 34×34 circular button centered 12px above bottom of scroll area.
pub fn render_jump_button(ui: &mut Ui<'_>, r: Rect, scroll_resp: &Response, working: bool) -> bool {
    let shown = ui.is_scrolled_up_by(scroll_resp, 96.0);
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
                let x = 9.0 + (i as f32 - 1.0) * 5.4;
                let y = 9.0 + if moving { 1.0 - 3.5 * lift } else { 0.0 };
                p.rounded(
                    Rect::new(x - 1.6, y - 1.6, 3.2, 3.2),
                    1.6,
                    ink.alpha(progress),
                );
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
