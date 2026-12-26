use cpui::{Align, Place, Rect, Side, Ui};

use crate::{
    chat::Chat,
    composer_menu,
    composer_mention_list::{MentionItems, render_list},
    context_bar::search_row,
    sessions::ProjectGroup,
    skin,
};

pub fn mention_query(draft: &str) -> Option<(usize, &str)> {
    let idx = draft.rfind('@')?;
    if idx > 0 && !draft[..idx].chars().next_back()?.is_whitespace() {
        return None;
    }
    let query = &draft[idx + 1..];
    (!query.contains(' ') && !query.contains('\n')).then_some((idx, query))
}

pub fn popup(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    box_rect: Rect,
    projects: &[ProjectGroup],
    file_key: impl std::hash::Hash + Copy,
    busy: bool,
) {
    let inline = (!chat.attach_open
        && !busy
        && chat.mention_dismissed.as_deref() != Some(chat.draft.as_str()))
    .then(|| mention_query(&chat.draft).map(|(s, q)| (s, q.to_owned())))
    .flatten();
    let open = chat.attach_open || inline.is_some();
    let query = inline
        .as_ref()
        .map_or_else(|| chat.attach_query.clone(), |(_, q)| q.clone());
    let waker = ui.waker();
    chat.mention_search.sync(&chat.cwd, &query, open, &waker);
    let shown = ui.animate_curve("mention-panel", f32::from(open), 1.0, crate::skin_motion::ease);
    if shown <= 0.01 || box_rect.w <= 0.0 {
        if !open {
            chat.mention_search.clear();
        }
        return;
    }
    let items = MentionItems::collect(chat, projects, &query);
    if inline.is_some() && items.is_empty() {
        return;
    }
    let (show_search, show_disk) = (
        chat.attach_open,
        chat.attach_open && chat.images.can_add(busy),
    );
    let panel_w = box_rect.w.min(520.0);
    let avail = (box_rect.y - 16.0).max(120.0) - if show_search { 88.0 } else { 44.0 };
    let list_max_h = 320.0_f32
        .min(ui.window_size().1 * 0.42)
        .min(avail.max(80.0));
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let place = Place::Anchored {
        anchor: Rect::new(box_rect.x, box_rect.y - 6.0, panel_w, box_rect.h),
        side: Side::Top,
        align: Align::Start,
    };
    let (mut chosen, mut pick_disk) = (None::<String>, false);
    let loading = chat.mention_search.loading();
    let (_, panel_resp) = ui
        .overlay(place)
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
            if show_search {
                search_row(ui, &mut chat.attach_query, "搜索文件、技能或会话");
            }
            ui.scroll()
                .w_fill()
                .max_h(list_max_h)
                .pb(2.0)
                .children(|ui| {
                    render_list(
                        ui,
                        &items,
                        show_disk,
                        loading,
                        open,
                        &mut pick_disk,
                        &mut chosen,
                    );
                });
            composer_menu::footer_hints(
                ui,
                &[("@", "引用文件"), ("/", "斜杠命令"), ("Esc", "关闭")],
            );
        });
    if chat.attach_open
        && ui.input().pressed
        && panel_resp.rect().w > 0.0
        && let Some((px, py)) = ui.input().pointer
        && !panel_resp.rect().contains(px, py)
        && !box_rect.contains(px, py)
    {
        chat.attach_open = false;
    }
    if pick_disk {
        chat.attach_open = false;
        chat.images.open_picker(ui, file_key);
    } else if let Some(insert) = chosen {
        chat.attach_open = false;
        if let Some((start, _)) = inline {
            chat.draft.truncate(start);
        } else if !chat.draft.is_empty() && !chat.draft.ends_with(' ') {
            chat.draft.push(' ');
        }
        chat.draft.push_str(&insert);
        chat.draft.push(' ');
        chat.focus_draft_end = true;
    }
}
