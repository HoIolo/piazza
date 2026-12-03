use cpui::{CursorIcon, Ui};

use super::panel_tabs::Kind;
use crate::{
    chat_ui::motion::ease,
    skin,
    skin_tokens::{fast_motion_factor, px},
};

pub fn new_tab_launcher(ui: &mut Ui<'_>) -> Option<Kind> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut picked = None;
    ui.scroll().fill().p(layout.medium).gap(2.0).children(|ui| {
        for kind in Kind::MENU {
            let (label, icon) = kind.meta();
            let hovered = ui.local(("launcher-hover", label), || false);
            let emphasis = ui.animate_curve(
                ("launcher-icon", label),
                f32::from(hovered),
                fast_motion_factor(),
                ease,
            );
            let icon_color = colors.tertiary.mix(colors.primary, emphasis);
            let (_, row) = ui
                .row()
                .w_fill()
                .h(34.0)
                .px(10.0)
                .gap(10.0)
                .items_center()
                .rounded(layout.item_radius)
                .as_button(label, None)
                .hover(|style| style.bg(colors.hover))
                .children_with_response(|ui| {
                    ui.icon(icon).size(16).text_color(icon_color).passive();
                    ui.text(label)
                        .text_size(px("fs-desc"))
                        .text_color(colors.primary);
                    ui.spacer();
                    if kind == Kind::Files {
                        let shortcut = if cfg!(target_os = "macos") {
                            "⌘P"
                        } else {
                            "Ctrl+P"
                        };
                        ui.row()
                            .px(6.0)
                            .py(2.0)
                            .rounded(layout.tree_radius)
                            .border(1, colors.border_subtle)
                            .bg(colors.code)
                            .children(|ui| {
                                ui.text(shortcut)
                                    .text_size(11.0)
                                    .text_color(colors.tertiary);
                            });
                    }
                });
            ui.local_mut(
                ("launcher-hover", label),
                || false,
                |value| *value = row.hovered(),
            );
            if row.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if row.clicked() {
                picked = Some(kind);
            }
        }
    });
    picked
}
