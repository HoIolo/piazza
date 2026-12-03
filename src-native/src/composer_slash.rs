use cpui::{Align, CursorIcon, IconName, Place, Rect, Side, Ui};

pub use crate::composer_slash_state::{SlashPick, apply_pick, handle_keys, sync_open};
use crate::{
    chat::Chat,
    composer_slash_state::{pick_for, slash_items},
    skin,
};

pub fn slash_popup(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    box_rect: Rect,
    query: Option<&str>,
) -> Option<SlashPick> {
    let open = query.is_some();
    let shown = ui.animate("slash-panel", if open { 1.0 } else { 0.0 });
    if shown <= 0.01 || box_rect.w <= 0.0 {
        return None;
    }
    let items = slash_items(chat, query.unwrap_or(""));
    let active = chat.slash_index.min(items.len().saturating_sub(1));
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let max_h = 280.0_f32
        .min(ui.window_size().1 * 0.36)
        .min((box_rect.y - 24.0).max(80.0));
    let place = Place::Anchored {
        anchor: Rect::new(box_rect.x, box_rect.y - 4.0, box_rect.w, box_rect.h),
        side: Side::Top,
        align: Align::Start,
    };
    let mut picked = None;
    let (_, panel_resp) = ui
        .overlay(place)
        .w(box_rect.w)
        .p(layout.tiny)
        .gap(0.0)
        .rounded(layout.palette_radius)
        .border(1, colors.popover_border)
        .bg(colors.popover_bg)
        .shadow(24, 8, colors.popover_shadow)
        .opacity(shown)
        .offset(0.0, (1.0 - shown) * 6.0)
        .children_with_response(|ui| {
            ui.scroll().w_fill().max_h(max_h).children(|ui| {
                if items.is_empty() {
                    ui.row().w_fill().p(layout.small).children(|ui| {
                        ui.text("没有匹配的命令")
                            .text_size(13.0)
                            .text_color(colors.secondary);
                    });
                }
                for (i, item) in items.iter().enumerate() {
                    let selected = i == active;
                    let (_, row) = ui
                        .row()
                        .w_fill()
                        .h(32.0)
                        .px(layout.small)
                        .py(layout.tiny)
                        .gap(layout.small)
                        .rounded(layout.item_radius)
                        .items_center()
                        .when(selected, |c| c.bg(colors.hover))
                        .hover(|s| s.bg(colors.hover))
                        .children_with_response(|ui| {
                            ui.icon(IconName::Terminal)
                                .size(15)
                                .text_color(colors.secondary)
                                .passive();
                            ui.text(format!("/{}", item.name))
                                .text_size(13.0)
                                .font_semibold()
                                .text_color(colors.primary);
                            if !item.description.is_empty() {
                                ui.text(&item.description)
                                    .text_size(13.0)
                                    .text_color(colors.secondary)
                                    .truncate()
                                    .w_fill();
                            }
                        });
                    if row.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if row.clicked() && open {
                        picked = Some(pick_for(&item.name));
                    }
                }
            });
        });
    if open
        && ui.input().pressed
        && panel_resp.rect().w > 0.0
        && let Some((px, py)) = ui.input().pointer
        && !panel_resp.rect().contains(px, py)
        && !box_rect.contains(px, py)
    {
        chat.slash_dismissed = Some(chat.draft.clone());
    }
    picked
}
