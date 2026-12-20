use cpui::{Align, CursorIcon, IconName, Key, Place, Rect, Side, Ui};

use super::{Workbench, chrome, portraits};
use crate::{
    orchestration::model::TaskAccess,
    sidebar_menu_ui::{group_label, menu_sep},
    skin,
};

#[derive(Clone)]
enum MentionKind {
    Agent {
        id: String,
        name: String,
        meta: String,
        desc: String,
        avatar: Option<String>,
        access: TaskAccess,
    },
    Ticket {
        id: i64,
        title: String,
        status: &'static str,
    },
    File {
        path: String,
        name: String,
        dir: String,
    },
}

impl MentionKind {
    fn insert_text(&self) -> String {
        match self {
            Self::Agent { id, .. } => format!("@{id} "),
            Self::Ticket { id, .. } => format!("@#{id} "),
            Self::File { path, .. } => format!("@{path} "),
        }
    }
}

/// Detect an active `@query` right at the tail of `draft`.
pub(super) fn active_query(draft: &str) -> Option<(usize, &str)> {
    let idx = draft.rfind('@')?;
    if idx > 0 {
        let prev = draft[..idx].chars().next_back()?;
        if !prev.is_whitespace() && !matches!(prev, '，' | ',' | '、' | '；' | ';' | '(' | '（') {
            return None;
        }
    }
    let query = &draft[idx + 1..];
    if query.contains(' ') || query.contains('\n') || query.contains('\t') {
        return None;
    }
    Some((idx, query))
}

/// Returns true if the popup consumed Enter/Tab so the composer must NOT submit the message.
pub(super) fn popup(state: &mut Workbench, ui: &mut Ui<'_>, box_rect: Rect, busy: bool) -> bool {
    let dismissed = state.mention_dismissed.as_deref() == Some(state.draft.as_str());
    let active = (!busy && !dismissed)
        .then(|| active_query(&state.draft).map(|(s, q)| (s, q.to_owned())))
        .flatten();
    let open = active.is_some();
    let query = active.as_ref().map_or("", |(_, q)| q.as_str());

    // Async project file search (skip while user explicitly searches tickets with `@#`)
    let search_files = open && !query.starts_with('#');
    let waker = ui.waker();
    state
        .mention_search
        .sync(&state.cwd, query, search_files, &waker);

    let shown = ui.animate("wb-mention-panel", if open { 1.0 } else { 0.0 });
    if !open {
        state.mention_selected = 0;
        if shown <= 0.01 {
            state.mention_search.clear();
        }
        return false;
    }

    let items = collect_items(state, query);
    if items.is_empty() && !state.mention_search.loading() {
        return false;
    }

    let mut consumed_enter = false;
    let mut chosen: Option<String> = None;
    let total = items.len();
    if total > 0 {
        state.mention_selected = state.mention_selected.min(total - 1);
        if ui.take_key(Key::Down) {
            state.mention_selected = (state.mention_selected + 1) % total;
        } else if ui.take_key(Key::Up) {
            state.mention_selected = if state.mention_selected == 0 {
                total - 1
            } else {
                state.mention_selected - 1
            };
        } else if ui.take_key(Key::Tab) {
            chosen = Some(items[state.mention_selected].insert_text());
            consumed_enter = true;
        }
    }
    if ui.take_key(Key::Escape) {
        state.mention_dismissed = Some(state.draft.clone());
        return true;
    }

    if shown <= 0.01 || box_rect.w <= 0.0 {
        if let (Some(text), Some((start, _))) = (chosen, active) {
            apply_mention(state, start, &text);
        }
        return consumed_enter;
    }

    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let avail = (box_rect.y - 16.0).max(120.0);
    let list_max_h = 300.0_f32
        .min(ui.window_size().1 * 0.42)
        .min(avail.max(80.0));
    let place = Place::Anchored {
        anchor: Rect::new(box_rect.x, box_rect.y - 4.0, box_rect.w, box_rect.h),
        side: Side::Top,
        align: Align::Start,
    };

    let loading = search_files && state.mention_search.loading();
    let selected_idx = state.mention_selected;
    ui.overlay(place)
        .w(box_rect.w)
        .p(layout.tiny)
        .gap(0.0)
        .rounded(layout.palette_radius)
        .border(1, colors.popover_border)
        .bg(colors.popover_bg)
        .shadow(24, 8, colors.popover_shadow)
        .opacity(shown)
        .offset(0.0, (1.0 - shown) * 6.0)
        .children(|ui| {
            ui.scroll().w_fill().max_h(list_max_h).pb(4.0).children(|ui| {
                let mut cur_group: Option<u8> = None;
                for (idx, item) in items.iter().enumerate() {
                    let g = match item {
                        MentionKind::Agent { .. } => 0,
                        MentionKind::Ticket { .. } => 1,
                        MentionKind::File { .. } => 2,
                    };
                    if cur_group != Some(g) {
                        if cur_group.is_some() {
                            menu_sep(ui);
                        }
                        group_label(
                            ui,
                            match g {
                                0 => "Agent 角色",
                                1 => "工单",
                                _ => "项目文件",
                            },
                        );
                        cur_group = Some(g);
                    }
                    let highlighted = idx == selected_idx;
                    if render_row(ui, item, highlighted) {
                        chosen = Some(item.insert_text());
                    }
                }
                if loading {
                    ui.row().w_fill().px(10.0).py(6.0).gap(6.0).items_center().children(|ui| {
                        ui.spinner().size(11.0);
                        ui.text("正在检索项目文件…")
                            .text_size(11.5)
                            .text_color(colors.tertiary);
                    });
                }
            });
        });

    if let (Some(text), Some((start, _))) = (chosen, active) {
        apply_mention(state, start, &text);
        consumed_enter = true;
    }

    consumed_enter
}

/// Apply the currently highlighted mention when user pressed Enter while popup was open.
pub(super) fn accept_selected_on_enter(state: &mut Workbench) -> bool {
    if state.mention_dismissed.as_deref() == Some(state.draft.as_str()) {
        return false;
    }
    let Some((start, q)) = active_query(&state.draft).map(|(s, q)| (s, q.to_owned())) else {
        return false;
    };
    let items = collect_items(state, &q);
    if items.is_empty() {
        return false;
    }
    let idx = state.mention_selected.min(items.len() - 1);
    let text = items[idx].insert_text();
    apply_mention(state, start, &text);
    true
}

fn apply_mention(state: &mut Workbench, start: usize, insert: &str) {
    state.draft.replace_range(start.., insert);
    state.mention_dismissed = None;
    state.mention_selected = 0;
}

fn collect_items(state: &Workbench, query: &str) -> Vec<MentionKind> {
    let q = query.trim().to_ascii_lowercase();
    let mut items = Vec::new();

    // 1. Enabled Agent Profiles
    if !q.starts_with('#') {
        for p in state.snapshot.profiles.iter().filter(|p| p.enabled) {
            let matches = q.is_empty()
                || p.id.to_ascii_lowercase().contains(&q)
                || p.name.to_ascii_lowercase().contains(&q)
                || p.description.to_ascii_lowercase().contains(&q);
            if !matches {
                continue;
            }
            let access = match p.access {
                TaskAccess::ReadOnly => "只读",
                TaskAccess::WorkspaceCopy => "隔离修改",
            };
            let meta = match &p.model {
                Some(m) => format!("{access} · {}", m.id.rsplit('/').next().unwrap_or(&m.id)),
                None => access.to_owned(),
            };
            items.push(MentionKind::Agent {
                id: p.id.clone(),
                name: p.name.clone(),
                meta,
                desc: p.description.clone(),
                avatar: p.avatar.clone(),
                access: p.access.clone(),
            });
            if items.len() >= 6 {
                break;
            }
        }
    }

    // 2. Recent / active tickets (`@#id`)
    let ticket_q = q.strip_prefix('#').unwrap_or(q.as_str());
    let mut seen_tids = Vec::new();
    let mut ticket_count = 0usize;
    let colors = skin::palette(false);
    for run in state.snapshot.runs.iter().take(6) {
        for task in &run.tasks {
            if seen_tids.contains(&task.id) {
                continue;
            }
            let id_str = task.id.to_string();
            let matches = ticket_q.is_empty()
                || id_str.contains(ticket_q)
                || task.input.title.to_ascii_lowercase().contains(ticket_q);
            if !matches {
                continue;
            }
            seen_tids.push(task.id);
            items.push(MentionKind::Ticket {
                id: task.id,
                title: task.input.title.clone(),
                status: chrome::status_style(&task.status, &colors).0,
            });
            ticket_count += 1;
            if ticket_count >= 4 {
                break;
            }
        }
        if ticket_count >= 4 {
            break;
        }
    }

    // 3. Project files (from async MentionSearch)
    if !q.starts_with('#') {
        for hit in state.mention_search.hits().iter().take(6) {
            items.push(MentionKind::File {
                path: hit.path.replace('\\', "/"),
                name: hit.name.clone(),
                dir: hit.dir.clone(),
            });
        }
    }

    items
}

fn render_row(ui: &mut Ui<'_>, item: &MentionKind, highlighted: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, row) = ui
        .row()
        .w_fill()
        .px(10.0)
        .py(7.0)
        .gap(8.0)
        .items_center()
        .rounded(7.0)
        .when(highlighted, |c| c.bg(colors.agent_tint))
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| match item {
            MentionKind::Agent {
                id,
                name,
                meta,
                desc,
                avatar,
                access,
            } => {
                let fallback = portraits::AgentRole::fallback_for(Some(id), access);
                portraits::circle_spec(ui, avatar.as_deref(), fallback, 22.0);
                ui.text(format!("@{id}"))
                    .text_size(12.5)
                    .font_semibold()
                    .text_color(colors.agent_accent)
                    .no_shrink();
                ui.text(name)
                    .text_size(12.5)
                    .font_medium()
                    .text_color(colors.primary)
                    .no_shrink();
                if !desc.is_empty() {
                    ui.text(desc)
                        .text_size(11.5)
                        .text_color(colors.secondary)
                        .truncate()
                        .w_fill();
                } else {
                    ui.spacer();
                }
                ui.text(meta)
                    .text_size(11.0)
                    .text_color(colors.tertiary)
                    .no_shrink();
            }
            MentionKind::Ticket { id, title, status } => {
                ui.icon(IconName::Diagram)
                    .size(13)
                    .text_color(colors.secondary)
                    .passive();
                ui.text(format!("#{id}"))
                    .text_size(12.0)
                    .font_semibold()
                    .text_color(colors.primary)
                    .no_shrink();
                ui.text(title)
                    .text_size(12.5)
                    .text_color(colors.secondary)
                    .truncate()
                    .w_fill();
                ui.text(*status)
                    .text_size(11.0)
                    .text_color(colors.tertiary)
                    .no_shrink();
            }
            MentionKind::File { name, dir, .. } => {
                ui.icon(IconName::FileCode)
                    .size(13)
                    .text_color(colors.secondary)
                    .passive();
                ui.text(name)
                    .text_size(12.5)
                    .text_color(colors.primary)
                    .no_shrink();
                if !dir.is_empty() {
                    ui.text(dir)
                        .text_size(11.5)
                        .text_color(colors.tertiary)
                        .truncate()
                        .w_fill();
                }
            }
        });
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    row.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_query_ignores_emails_and_handles_cjk_boundaries() {
        assert_eq!(active_query("联系 user@example.com 即可"), None);
        assert_eq!(active_query("已输入 @reviewer "), None);
        assert_eq!(active_query("@rev"), Some((0, "rev")));
        assert_eq!(
            active_query("请帮忙，@arch"),
            Some(("请帮忙，".len(), "arch"))
        );
        assert_eq!(active_query("关联 @#12"), Some(("关联 ".len(), "#12")));
    }

    #[test]
    fn apply_mention_replaces_utf8_cjk_suffix_safely() {
        let mut wb = Workbench::default();
        wb.draft = "请帮我看看，@rev".into();
        let (start, _) = active_query(&wb.draft).unwrap();
        apply_mention(&mut wb, start, "@reviewer ");
        assert_eq!(wb.draft, "请帮我看看，@reviewer ");
    }
}
