use cpui::{CursorIcon, IconName, Ui};

use crate::{
    chat_ui::motion::ease,
    skin,
    skin_presets::{self, Preset},
    skin_tokens::{fast_motion_factor, px},
};

pub fn render(ui: &mut Ui<'_>, selected: &str) -> Option<&'static str> {
    let layout = skin::layout();
    let available = (ui.available_width() - 2.0 * layout.gutter).max(1.0);
    let count = ((available + layout.small) / (148.0 + layout.small))
        .floor()
        .max(1.0) as usize;
    let width = ((available - (count - 1) as f32 * layout.small) / count as f32).max(1.0);
    let mut pick = None;
    ui.column()
        .w_fill()
        .px(layout.gutter)
        .pt(layout.medium)
        .pb(layout.gutter)
        .gap(layout.small)
        .children(|ui| {
            for row in skin_presets::presets().chunks(count) {
                ui.row().w_fill().gap(layout.small).children(|ui| {
                    for preset in row {
                        if ui.key(&preset.id, |ui| {
                            render_preset(ui, preset, width, selected == preset.id)
                        }) {
                            pick = Some(preset.id.as_str());
                        }
                    }
                });
            }
        });
    pick
}

fn render_preset(ui: &mut Ui<'_>, preset: &Preset, width: f32, active: bool) -> bool {
    let layout = skin::layout();
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let hovered = ui.local("preset-hovered", || false);
    let emphasis = ui.animate_curve(
        "preset-lift",
        f32::from(hovered),
        fast_motion_factor(),
        ease,
    );
    let title = if active {
        format!("{}，已选中", preset.name)
    } else {
        preset.name.clone()
    };
    let (_, card) = ui
        .column()
        .w(width)
        .p(layout.small)
        .gap(layout.small)
        .offset(0.0, -emphasis)
        .rounded(layout.item_radius)
        .bg(colors.canvas)
        .as_button(title, None)
        .border(
            1,
            if active {
                colors.blue
            } else {
                colors.border.mix(colors.border_strong, emphasis)
            },
        )
        .children_with_response(|ui| {
            super::appearance_sample::preview(
                ui,
                preset.palette(dark),
                (width - 2.0 * layout.small).max(1.0),
            );
            ui.row()
                .w_fill()
                .px(2.0)
                .gap(layout.tiny)
                .items_center()
                .children(|ui| {
                    ui.text(&preset.name)
                        .text_size(px("fs-desc"))
                        .font_medium()
                        .truncate();
                    if active {
                        ui.spacer();
                        ui.icon(IconName::Check)
                            .size(14)
                            .text_color(colors.blue)
                            .passive();
                    }
                });
            ui.row().px(2.0).w_fill().children(|ui| {
                ui.text(&preset.tagline)
                    .text_size(px("fs-code"))
                    .text_color(colors.tertiary)
                    .truncate();
            });
        });
    ui.local_mut(
        "preset-hovered",
        || false,
        |hovered| *hovered = card.hovered(),
    );
    if card.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    card.clicked()
}
