use cpui::{Color, Rect, Ui};

use crate::{skin, skin_tokens::px};

/// Exact React `.badge` / `.badgeAccent`: 18px inline pill badge.
pub fn badge(ui: &mut Ui<'_>, text: &str, accent: bool) {
    let colors = skin::palette(ui.theme().is_dark());
    let (fg, bg) = if accent {
        (colors.blue, colors.blue.alpha(0.14))
    } else {
        (colors.secondary, colors.hover)
    };
    ui.row()
        .h(18.0)
        .px(7.0)
        .center()
        .rounded(px("r-pill"))
        .bg(bg)
        .children(|ui| {
            ui.text(text)
                .text_size(px("fs-code"))
                .text_color(fg)
                .no_shrink();
        });
}

/// Exact React `.connectedBadge`: green dot + status text inline beside title.
pub fn connected_badge(ui: &mut Ui<'_>, text: &str) {
    let add = skin::palette(ui.theme().is_dark()).diff_add;
    ui.row()
        .h(20.0)
        .px(8.0)
        .gap(5.0)
        .items_center()
        .rounded(px("r-pill"))
        .bg(add.alpha(0.12))
        .children(|ui| {
            ui.canvas(6.0, 6.0)
                .passive()
                .paint(move |p| p.rounded(Rect::new(0.0, 0.0, 6.0, 6.0), 3.0, add));
            ui.text(text)
                .text_size(px("fs-code"))
                .text_color(add)
                .no_shrink();
        });
}

/// Exact React `.empty`: centered muted message inside a capability card.
pub fn empty_state(ui: &mut Ui<'_>, text: &str) {
    let color = skin::palette(ui.theme().is_dark()).secondary;
    ui.row()
        .w_fill()
        .py(px("sp-8"))
        .px(px("sp-4"))
        .justify_center()
        .children(|ui| {
            ui.text(text).text_size(px("fs-desc")).text_color(color);
        });
}

pub fn tag_chip(ui: &mut Ui<'_>, text: &str, fg: Color, bg: Color) {
    ui.row()
        .px(6.0)
        .py(1.0)
        .rounded(px("r-pill"))
        .bg(bg)
        .children(|ui| {
            ui.text(text)
                .text_size(px("fs-code"))
                .text_color(fg)
                .no_shrink();
        });
}
