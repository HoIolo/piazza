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
pub fn render_jump_button(ui: &mut Ui<'_>, r: Rect, scroll_resp: &Response) -> bool {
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
        .rounded(17.0)
        .bg(colors.surface)
        .border(1, colors.border)
        .shadow(5, 2, Color::hex(0x000000).alpha(0.08))
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(IconName::ArrowDown)
                .size(18)
                .text_color(colors.primary)
                .passive();
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if btn.clicked() {
        ui.scroll_to_bottom(scroll_resp);
    }
    btn.clicked()
}
