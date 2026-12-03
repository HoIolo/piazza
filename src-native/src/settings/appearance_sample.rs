use cpui::{Color, Ui};

use crate::{skin, skin_presets, skin_tokens::px};
pub(super) fn preview(ui: &mut Ui<'_>, palette: &skin_presets::PresetPalette, width: f32) {
    let ink = skin_presets::color(&palette.ink);
    let sidebar = skin_presets::color(&palette.sidebar);
    let canvas = skin_presets::color(&palette.surface);
    let accent = skin_presets::color(&palette.accent);
    let diff = skin_presets::color(&palette.diff_add);
    let sidebar_width = width * 0.3;
    let sidebar_content = (sidebar_width - 10.0).max(1.0);
    let canvas_content = (width - sidebar_width - 16.0).max(1.0);
    ui.row()
        .w_fill()
        .h(54.0)
        .rounded(skin::layout().tree_radius)
        .overflow_hidden()
        .bg(canvas)
        .border(1, ink.alpha(0.1))
        .children(|ui| {
            ui.column()
                .w(sidebar_width)
                .h_fill()
                .py(6.0)
                .px(5.0)
                .gap(4.0)
                .bg(sidebar)
                .children(|ui| {
                    bar(ui, sidebar_content * 0.78, ink.alpha(0.72));
                    bar(ui, sidebar_content * 0.62, ink.alpha(0.35));
                    bar(ui, sidebar_content * 0.48, ink.alpha(0.35));
                });
            ui.column().fill().py(7.0).px(8.0).gap(4.0).children(|ui| {
                bar(ui, canvas_content * 0.72, ink.alpha(0.72));
                bar(ui, canvas_content * 0.62, ink.alpha(0.35));
                ui.spacer();
                ui.row().w_fill().items_center().children(|ui| {
                    ui.row()
                        .size(8.0, 8.0)
                        .rounded(px("r-pill"))
                        .bg(diff)
                        .children(|_| {});
                    ui.spacer();
                    ui.row()
                        .size(24.0, 5.0)
                        .rounded(px("r-pill"))
                        .bg(accent)
                        .children(|_| {});
                });
            });
        });
}

fn bar(ui: &mut Ui<'_>, width: f32, color: Color) {
    ui.row()
        .size(width, 4.0)
        .rounded(px("r-pill"))
        .bg(color)
        .children(|_| {});
}
