use cpui::{CursorIcon, IconName, Ui};

pub use super::list_badges::{badge, connected_badge, empty_state, tag_chip};
use crate::{form_controls, skin, skin_tokens::px};

/// Exact React `<Pill>` button: 28px tall capsule with subtle border & hover fill.
pub fn pill_button(ui: &mut Ui<'_>, icon: Option<IconName>, label: &str, disabled: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let fg = if disabled {
        colors.tertiary
    } else {
        colors.primary
    };
    let (_, btn) = ui
        .row()
        .h(28.0)
        .px(12.0)
        .gap(6.0)
        .items_center()
        .rounded(px("r-pill"))
        .bg(colors.surface)
        .border(1, colors.border)
        .as_button(label, None)
        .when(!disabled, |r| r.hover(|s| s.bg(colors.hover)))
        .disabled(disabled)
        .children_with_response(|ui| {
            if let Some(name) = icon {
                ui.icon(name).size(13).text_color(fg).passive();
            }
            ui.text(label)
                .text_size(px("fs-desc"))
                .text_color(fg)
                .no_shrink();
        });
    if !disabled && btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    !disabled && btn.clicked()
}

/// Exact React `.iconBtn`: 28×28 icon button with danger hover tint.
pub fn icon_action(ui: &mut Ui<'_>, icon: IconName, label: &str, danger: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let hovered = ui.local(("cap-icon", label), || false);
    let fg = if hovered && danger {
        colors.diff_del
    } else if hovered {
        colors.primary
    } else {
        colors.secondary
    };
    let (_, btn) = ui
        .row()
        .size(28.0, 28.0)
        .center()
        .rounded(skin::layout().item_radius)
        .as_button(label, None)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(icon).size(14).text_color(fg).passive();
        });
    ui.local_mut(("cap-icon", label), || false, |h| *h = btn.hovered());
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    btn.clicked()
}

/// Unified search input with icon, clear button, and focus halo.
pub fn search_box(ui: &mut Ui<'_>, query: &mut String, placeholder: &str, max_w: Option<f32>) {
    let input = form_controls::search_input(ui, query, placeholder);
    let input = if let Some(w) = max_w {
        input.w(w)
    } else {
        input
    };
    input.show();
}

/// Exact React `.item` row: 12px/16px padded flex row with main column + actions cluster.
pub fn list_row(
    ui: &mut Ui<'_>,
    main: impl FnOnce(&mut Ui<'_>),
    actions: impl FnOnce(&mut Ui<'_>),
) {
    let layout = skin::layout();
    ui.row()
        .w_fill()
        .px(layout.gutter)
        .py(layout.medium)
        .gap(layout.gutter)
        .items_center()
        .children(|ui| {
            ui.column().fill().gap(3.0).children(main);
            ui.row().gap(layout.tiny).items_center().children(actions);
        });
}
