use cpui::{CursorIcon, IconName, Rect, Ui};

use super::{panel_header::HeaderAction, panel_tabs::Tab};
use crate::{
    chat_ui::motion::ease,
    skin,
    skin_tokens::{fast_motion_factor, px},
};
pub(super) fn render_tab(ui: &mut Ui<'_>, tab: &Tab, active: bool) -> (Option<HeaderAction>, Rect) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let (title, icon) = tab.kind.meta();
    let title = if tab.index > 1 {
        format!("{title} {}", tab.index)
    } else {
        title.to_owned()
    };
    let hover = ui.local("workspace-tab-hover", || false);
    let emphasis = ui.animate_curve(
        "workspace-tab-emphasis",
        f32::from(hover || active),
        fast_motion_factor(),
        ease,
    );
    let accent = ui.animate_curve(
        "workspace-tab-active",
        f32::from(active),
        fast_motion_factor(),
        ease,
    );
    let fg = colors.tertiary.mix(colors.primary, emphasis);
    let bg = colors
        .sidebar_hover
        .alpha(colors.sidebar_hover.a * emphasis)
        .mix(colors.surface, accent);
    let mut action = None;
    let (_, hit) = ui
        .row()
        .h(28.0)
        .pl(layout.small)
        .pr(layout.tiny)
        .gap(2.0)
        .items_center()
        .rounded(layout.item_radius)
        .border(
            1,
            colors.border_subtle.alpha(colors.border_subtle.a * accent),
        )
        .bg(bg)
        .children_with_response(|ui| {
            let (_, select) = ui
                .row()
                .h_fill()
                .px(2.0)
                .gap(5.0)
                .items_center()
                .as_button(&title, None)
                .children_with_response(|ui| {
                    ui.icon(icon).size(14).text_color(fg).passive();
                    ui.text(&title)
                        .text_size(px("fs-desc"))
                        .font_medium()
                        .text_color(fg)
                        .no_shrink();
                });
            let (_, close) = ui
                .row()
                .w(20.0)
                .h(20.0)
                .center()
                .rounded(5.0)
                .opacity(0.45 + 0.55 * emphasis)
                .hover(|s| s.bg(colors.hover))
                .as_button(format!("关闭{title}"), None)
                .children_with_response(|ui| {
                    ui.icon(IconName::Close).size(12).text_color(fg).passive();
                });
            if close.clicked() {
                action = Some(HeaderAction::Close(tab.id, tab.has_content()));
            } else if select.clicked() {
                action = Some(HeaderAction::Select(tab.id));
            }
        });
    ui.local_mut(
        "workspace-tab-hover",
        || false,
        |hover| *hover = hit.hovered(),
    );
    if hit.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    (action, hit.rect())
}
