use cpui::{Align, Place, Rect, Side, Ui};

pub use crate::composer_slash_state::{SlashPick, apply_pick, handle_keys, sync_open};
use crate::{
    chat::Chat,
    composer_menu,
    composer_slash_state::{group_title, pick_for, slash_items},
    skin,
};

pub fn slash_popup(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    box_rect: Rect,
    query: Option<&str>,
) -> Option<SlashPick> {
    let open = query.is_some();
    let shown = ui.animate_curve("slash-panel", f32::from(open), 1.0, crate::skin_motion::ease);
    if shown <= 0.01 || box_rect.w <= 0.0 {
        return None;
    }
    let items = slash_items(chat, query.unwrap_or(""));
    let active = chat.slash_index.min(items.len().saturating_sub(1));
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    let panel_w = box_rect.w.min(560.0);
    let max_h = 336.0_f32
        .min(ui.window_size().1 * 0.44)
        .min((box_rect.y - 52.0).max(80.0));
    let place = Place::Anchored {
        anchor: Rect::new(box_rect.x, box_rect.y - 6.0, panel_w, box_rect.h),
        side: Side::Top,
        align: Align::Start,
    };
    let mut picked = None;
    let (_, panel_resp) = ui
        .overlay(place)
        .occludes_native()
        .w(panel_w)
        .p(6.0)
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
                    ui.row().w_fill().px(10.0).py(14.0).center().children(|ui| {
                        ui.text("没有匹配的命令")
                            .text_size(13.0)
                            .text_color(colors.tertiary);
                    });
                } else {
                    let mut last_group = "";
                    for (i, item) in items.iter().enumerate() {
                        let group = group_title(&item.source);
                        if group != last_group {
                            composer_menu::section_header(ui, group, !last_group.is_empty());
                            last_group = group;
                        }
                        let icon = composer_menu::command_icon(&item.name, &item.source);
                        let label = format!("/{}", item.name);
                        let desc = (!item.description.is_empty()).then_some(item.description.as_str());
                        let row = composer_menu::row(ui, icon, &label, desc, None, i == active);
                        if row.clicked() && open {
                            picked = Some(pick_for(&item.name));
                        }
                    }
                }
            });
            composer_menu::footer_hints(
                ui,
                &[
                    ("↑↓", "选择"),
                    ("Tab", "补全"),
                    ("Enter", "执行"),
                    ("Esc", "关闭"),
                ],
            );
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
