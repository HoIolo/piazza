use cpui::{CursorIcon, Stroke, Ui};

use crate::{chat_ui::motion::ease, skin, skin_tokens::px};

/// The hover belongs to the whole row. The disclosure and its trailing actions
/// have separate hit areas and keyboard targets.
pub(super) fn header<R>(
    ui: &mut Ui<'_>,
    label: &str,
    expanded: Option<bool>,
    summary: impl FnOnce(&mut Ui<'_>),
    actions: impl FnOnce(&mut Ui<'_>) -> R,
) -> (bool, R) {
    let (colors, layout) = (skin::palette(ui.theme().is_dark()), skin::layout());
    ui.column().w_fill().p(layout.tiny).children(|ui| {
        ui.row()
            .w_fill()
            .items_center()
            .rounded(layout.item_radius)
            .when(expanded.is_some(), |r| {
                r.hover(|s| s.bg(colors.hover.alpha(colors.hover.a * 0.7)))
            })
            .children(|ui| {
                let (_, info) = ui
                    .row()
                    .fill()
                    .px(layout.medium)
                    .py(layout.small)
                    .gap(layout.medium)
                    .items_center()
                    .rounded(layout.item_radius)
                    .when(expanded.is_some(), |r| r.as_button(label, expanded))
                    .children_with_response(summary);
                if expanded.is_some() && info.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                let result = ui
                    .row()
                    .pr(layout.medium)
                    .gap(layout.small)
                    .items_center()
                    .children(actions);
                (expanded.is_some() && info.clicked(), result)
            })
    })
}

pub(super) fn chevron(ui: &mut Ui<'_>, open: bool) {
    let colors = skin::palette(ui.theme().is_dark());
    let progress = ui.animate_curve("provider-chevron", f32::from(open), 1.0, ease);
    let size = px("fs-body");
    let ink = colors.secondary.mix(colors.blue_link, progress);
    ui.canvas(size, size).passive().paint(move |p| {
        let c = size * 0.5;
        let half = size * 0.25;
        let d = half * (0.5 - progress);
        p.strokes(
            &[
                Stroke::Line(c - half, c - d, c, c + d),
                Stroke::Line(c, c + d, c + half, c - d),
            ],
            1.2,
            ink,
        );
    });
}
