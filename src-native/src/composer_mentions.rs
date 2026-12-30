use cpui::{Align, Key, Place, Rect, Side, Ui};

use crate::{
    chat::Chat,
    composer_menu,
    composer_mention_list::{MentionItems, MentionSelection, render_list},
    composer_session_refs,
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

/// Active inline `@` mention span (works both when idle and during active turns/Swarms so
/// users can autocomplete `@worker`, `@file`, or `@session` mid-run).
pub fn active_inline_query(chat: &Chat) -> Option<(usize, String)> {
    if chat.attach_open || chat.mention_dismissed.as_deref() == Some(chat.draft.as_str()) {
        return None;
    }
    mention_query(&chat.draft).map(|(start, q)| (start, q.to_owned()))
}

pub fn is_inline_empty(chat: &Chat, projects: &[ProjectGroup], busy: bool) -> bool {
    let Some((_, query)) = active_inline_query(chat) else {
        return true;
    };
    MentionItems::collect(chat, projects, &query, busy, true).is_empty()
}

pub fn handle_keys(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    projects: &[ProjectGroup],
    busy: bool,
) -> Option<(Option<usize>, MentionSelection)> {
    let (start, query, inline) = if chat.attach_open {
        let key = format!("\0attach:{}", chat.attach_query);
        if chat.mention_last_draft != key {
            chat.mention_index = 0;
            chat.mention_last_draft = key;
        }
        (None, chat.attach_query.clone(), false)
    } else {
        if chat.mention_last_draft != chat.draft {
            chat.mention_index = 0;
            chat.mention_last_draft = chat.draft.clone();
        }
        let (start, query) = active_inline_query(chat)?;
        if ui.take_key(Key::Escape) {
            chat.mention_dismissed = Some(chat.draft.clone());
            return None;
        }
        (Some(start), query, true)
    };
    let items = MentionItems::collect(chat, projects, &query, busy, inline);
    let selections = items.selectable_items();
    if selections.is_empty() || ui.input().shift || ui.input().command {
        return None;
    }
    let len = selections.len();
    chat.mention_index = chat.mention_index.min(len - 1);
    if ui.take_key(Key::Enter) || ui.take_key(Key::Tab) {
        return Some((start, selections[chat.mention_index].clone()));
    }
    if ui.take_key(Key::Up) {
        chat.mention_index = (chat.mention_index + len - 1) % len;
    } else if ui.take_key(Key::Down) {
        chat.mention_index = (chat.mention_index + 1) % len;
    }
    None
}

pub fn apply_selection(chat: &mut Chat, start: Option<usize>, selection: MentionSelection) {
    chat.attach_open = false;
    chat.attach_query.clear();
    match selection {
        MentionSelection::Text(insert) => {
            if let Some(start) = start {
                chat.draft.truncate(start);
            } else if !chat.draft.is_empty() && !chat.draft.ends_with(' ') {
                chat.draft.push(' ');
            }
            chat.draft.push_str(&insert);
            chat.draft.push(' ');
        }
        MentionSelection::Session(session_ref) => {
            if let Some(start) = start {
                chat.draft.truncate(start);
            }
            composer_session_refs::add_ref(&mut chat.session_refs, session_ref);
        }
    }
    chat.mention_index = 0;
    chat.mention_dismissed = None;
    chat.mention_last_draft = chat.draft.clone();
    chat.focus_draft_end = true;
}

pub fn popup(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    box_rect: Rect,
    projects: &[ProjectGroup],
    file_key: impl std::hash::Hash + Copy,
    busy: bool,
) {
    let inline = active_inline_query(chat);
    let open = chat.attach_open || inline.is_some();
    let query = inline
        .as_ref()
        .map_or_else(|| chat.attach_query.clone(), |(_, q)| q.clone());
    let waker = ui.waker();
    chat.mention_search.sync(&chat.cwd, &query, open, &waker);
    let items = MentionItems::collect(chat, projects, &query, busy, inline.is_some());
    let visible = open && (chat.attach_open || !items.is_empty());
    let shown = ui.animate_curve(
        "mention-panel",
        f32::from(visible),
        1.0,
        crate::skin_motion::ease,
    );
    if shown <= 0.01 || box_rect.w <= 0.0 {
        if !open {
            chat.mention_search.clear();
        }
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
    let count = items.selectable_items().len();
    let active = (count > 0 && (inline.is_some() || chat.attach_open))
        .then(|| chat.mention_index.min(count.saturating_sub(1)));
    let (mut chosen, mut pick_disk) = (None::<MentionSelection>, false);
    let loading = chat.mention_search.loading();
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
                        visible,
                        active,
                        &mut pick_disk,
                        &mut chosen,
                    );
                });
            if !items.workers.is_empty() {
                composer_menu::footer_hints(
                    ui,
                    &[("↑↓", "选择"), ("Enter", "插入"), ("Esc", "关闭")],
                );
            } else {
                composer_menu::footer_hints(
                    ui,
                    &[("@", "引用文件/会话"), ("/", "斜杠命令"), ("Esc", "关闭")],
                );
            }
        });
    if visible
        && ui.input().pressed
        && panel_resp.rect().w > 0.0
        && let Some((px, py)) = ui.input().pointer
        && !panel_resp.rect().contains(px, py)
        && !box_rect.contains(px, py)
    {
        if chat.attach_open {
            chat.attach_open = false;
        } else if inline.is_some() {
            chat.mention_dismissed = Some(chat.draft.clone());
        }
    }
    if pick_disk {
        chat.attach_open = false;
        chat.images.open_picker(ui, file_key);
    } else if let Some(selection) = chosen {
        apply_selection(chat, inline.map(|(s, _)| s), selection);
    }
}
