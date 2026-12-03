pub mod select;
mod select_menu;
#[cfg(test)]
mod tests;
pub mod text;
mod text_actions;
pub mod textarea;

use cpui::{Color, Ui};

pub use select::select;
pub use text::{search_input, text_input};
pub use textarea::textarea;

use crate::{skin, skin_tokens::px};

pub(crate) const FOCUS_RING_W: f32 = 2.5;
pub(crate) const HEIGHT_DEFAULT: f32 = 34.0;
pub(crate) const HEIGHT_COMPACT: f32 = 30.0;

/// Shared visual chrome for all Piazza form inputs, textareas, and selects.
#[derive(Clone, Copy)]
pub(crate) struct FieldChrome {
    pub bg: Color,
    pub bg_focus: Color,
    pub bg_disabled: Color,
    pub border: Color,
    pub border_hover: Color,
    pub border_focus: Color,
    pub ring: Color,
    pub radius: f32,
}

impl FieldChrome {
    pub(crate) fn for_theme(dark: bool) -> Self {
        let colors = skin::palette(dark);
        let bg = if dark {
            colors.canvas
        } else {
            colors.surface.mix(colors.sidebar, 0.45)
        };
        let bg_focus = if dark {
            colors.surface.mix(colors.canvas, 0.35)
        } else {
            colors.surface
        };
        Self {
            bg,
            bg_focus,
            bg_disabled: colors.hover,
            border: colors.border_outline,
            border_hover: colors.primary.alpha(0.28),
            border_focus: colors.blue,
            ring: colors.blue.alpha(if dark { 0.24 } else { 0.16 }),
            radius: skin::layout().item_radius,
        }
    }
}

/// Standard form field container: 13px medium label + control + optional 12px tertiary hint.
pub fn field(ui: &mut Ui<'_>, label: &str, hint: Option<&str>, control: impl FnOnce(&mut Ui<'_>)) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.column().w_fill().gap(6.0).children(|ui| {
        ui.text(label)
            .text_size(px("fs-desc"))
            .font_medium()
            .text_color(colors.primary);
        control(ui);
        if let Some(h) = hint {
            ui.text(h)
                .text_size(px("fs-code"))
                .text_color(colors.tertiary)
                .w_fill();
        }
    });
}

/// Horizontal label + right-aligned control row inside forms.
pub fn inline_field(ui: &mut Ui<'_>, label: &str, control: impl FnOnce(&mut Ui<'_>)) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row().w_fill().items_center().children(|ui| {
        ui.text(label)
            .text_size(px("fs-desc"))
            .font_medium()
            .text_color(colors.primary);
        ui.spacer();
        control(ui);
    });
}

/// Standard modal dialog footer: styled error banner + right-aligned Cancel / Confirm buttons.
pub fn footer(ui: &mut Ui<'_>, error: Option<&str>, confirm: &str) -> Option<bool> {
    let colors = skin::palette(ui.theme().is_dark());
    let layout = skin::layout();
    if let Some(err) = error {
        ui.row()
            .w_fill()
            .px(layout.medium)
            .py(layout.small)
            .rounded(layout.item_radius)
            .bg(colors.danger_surface)
            .border(1, colors.diff_del.alpha(0.30))
            .children(|ui| {
                ui.text(err)
                    .text_size(px("fs-desc"))
                    .text_color(colors.error)
                    .w_fill();
            });
    }
    ui.row()
        .w_fill()
        .pt(6.0)
        .justify_end()
        .gap(layout.small)
        .children(|ui| {
            let cancel = ui.button("取消").outline().small().clicked();
            let save = ui.button(confirm).primary().small().clicked();
            save.then_some(true).or(cancel.then_some(false))
        })
}
