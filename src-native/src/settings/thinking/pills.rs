use cpui::{Color, CursorIcon, Ui};

use super::map::{self, LEVELS, LevelMap, LevelState};
use crate::{skin, skin_tokens::px};

pub(super) fn level_summary(ui: &mut Ui<'_>, map: Option<&LevelMap>) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.flow().w_fill().gap(4.0).children(|ui| {
        for level in LEVELS.iter().copied().filter(|&l| l != "off") {
            let on = map::is_available(level, map);
            let ext = map::is_extended(level);
            let (bg, fg) = if on {
                (colors.blue.alpha(0.14), colors.blue)
            } else {
                (colors.hover, colors.tertiary)
            };
            let border = if on && ext {
                colors.blue.alpha(0.40)
            } else {
                bg.alpha(0.0)
            };
            ui.row()
                .px(8.0)
                .py(2.0)
                .rounded(px("r-pill"))
                .bg(bg)
                .border(1, border)
                .children(|ui| {
                    let t = ui.text(map::label(level)).text_size(11.5).text_color(fg);
                    if on {
                        t.font_medium();
                    }
                });
        }
        if !map::supports_off(map) {
            ui.row()
                .px(8.0)
                .py(2.0)
                .rounded(px("r-pill"))
                .border(1, colors.border)
                .children(|ui| {
                    ui.text("不支持关闭")
                        .text_size(11.5)
                        .text_color(colors.tertiary);
                });
        }
    });
}

pub(super) fn level_pill(ui: &mut Ui<'_>, level: &str, map: Option<&LevelMap>) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let state = map::state_of(level, map);
    let mapped = map.and_then(|m| m.get(level)).and_then(Option::as_deref);
    let (bg, border, fg) = match state {
        LevelState::On => (
            colors.blue.alpha(0.12),
            colors.blue.alpha(0.45),
            colors.blue,
        ),
        LevelState::Off => (colors.surface, colors.border_subtle, colors.tertiary),
        LevelState::Default => (colors.surface, colors.border, colors.primary),
    };
    let name = map::label(level);
    let display = if state == LevelState::Off {
        format!("× {name}")
    } else {
        name.to_owned()
    };
    let (_, btn) = ui
        .row()
        .px(10.0)
        .py(4.0)
        .gap(5.0)
        .items_center()
        .rounded(px("r-pill"))
        .bg(bg)
        .border(1, border)
        .as_button(name, None)
        .hover(|s| s.border(1, colors.border_strong))
        .children_with_response(|ui| {
            ui.text(&display)
                .text_size(px("fs-desc"))
                .font_medium()
                .text_color(fg);
            if let Some(val) = mapped {
                ui.text(val)
                    .mono()
                    .text_size(11.5)
                    .text_color(colors.tertiary);
            }
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    btn.clicked()
}

pub(super) fn badge(ui: &mut Ui<'_>, text: &str, fg: Color, bg: Color) {
    ui.row()
        .px(6.0)
        .py(1.0)
        .rounded(px("r-pill"))
        .bg(bg)
        .children(|ui| {
            ui.text(text).text_size(11.5).text_color(fg).no_shrink();
        });
}
