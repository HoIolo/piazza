use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use cpui::{CursorIcon, IconName, Rect, Ui};

use super::{
    file_icons::{entry_visual_expanded, format_size, reveal_label},
    file_menu::{self, FileAction},
};
use crate::{external, files::WorkspaceEntry, skin};

const INDENT_STEP: f32 = 16.0;

pub enum HeaderEvent {
    BackToTree,
    NewFile,
    NewFolder,
    Refresh,
}

enum TreeRow<'a> {
    Entry {
        entry: &'a WorkspaceEntry,
        depth: usize,
        expanded: bool,
        loading: bool,
    },
    Placeholder {
        parent: &'a str,
        depth: usize,
        label: &'static str,
    },
}

pub fn header_bar(ui: &mut Ui<'_>, cwd: &str, preview_path: Option<&str>) -> Option<HeaderEvent> {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let mut event = None;
    let root_label = super::basename_or(cwd, "项目根目录");
    let parts: Vec<&str> = preview_path
        .map(|p| p.split(['/', '\\']).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    let browsing = preview_path.is_none();

    ui.row()
        .w_fill()
        .h(30.0)
        .gap(layout.tiny)
        .items_center()
        .children(|ui| {
            if !browsing
                && ui
                    .button("返回文件列表")
                    .icon(IconName::ArrowLeft)
                    .icon_only()
                    .small()
                    .ghost()
                    .clicked()
            {
                event = Some(HeaderEvent::BackToTree);
            }
            ui.row()
                .fill()
                .gap(2.0)
                .items_center()
                .overflow_hidden()
                .children(|ui| {
                    if crumb_btn(ui, root_label, browsing) && !browsing {
                        event = Some(HeaderEvent::BackToTree);
                    }
                    for (idx, part) in parts.iter().enumerate() {
                        ui.icon(IconName::ChevronRight)
                            .size(12)
                            .text_color(colors.tertiary)
                            .passive();
                        let last = idx + 1 == parts.len();
                        crumb_btn(ui, part, last);
                    }
                });
            if browsing {
                if ui
                    .button("新建文件")
                    .icon(IconName::File)
                    .icon_only()
                    .small()
                    .ghost()
                    .clicked()
                {
                    event = Some(HeaderEvent::NewFile);
                }
                if ui
                    .button("新建文件夹")
                    .icon(IconName::FolderPlus)
                    .icon_only()
                    .small()
                    .ghost()
                    .clicked()
                {
                    event = Some(HeaderEvent::NewFolder);
                }
                if ui
                    .button("刷新目录")
                    .icon(IconName::Refresh)
                    .icon_only()
                    .small()
                    .ghost()
                    .clicked()
                {
                    event = Some(HeaderEvent::Refresh);
                }
            }
        });
    event
}

fn crumb_btn(ui: &mut Ui<'_>, label: &str, current: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .px(4.0)
        .py(2.0)
        .rounded(5.0)
        .when(!current, |r| r.hover(|s| s.bg(colors.hover)))
        .children_with_response(|ui| {
            let text = ui
                .text(label)
                .text_size(12.5)
                .text_color(if current {
                    colors.primary
                } else {
                    colors.secondary
                })
                .truncate();
            if current {
                text.font_medium();
            }
        });
    if !current && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    !current && resp.clicked()
}

pub fn tree_rows(
    ui: &mut Ui<'_>,
    root_entries: &[WorkspaceEntry],
    children: &HashMap<String, Vec<WorkspaceEntry>>,
    expanded: &HashSet<String>,
    loading: &HashSet<String>,
    query: &str,
) -> Option<FileAction> {
    let q = query.trim().to_lowercase();
    let mut rows = Vec::new();
    flatten_tree(root_entries, children, expanded, loading, &q, 0, &mut rows);

    if rows.is_empty() {
        let msg = if q.is_empty() {
            "此文件夹为空"
        } else {
            "没有匹配的文件或目录"
        };
        let colors = skin::palette(ui.theme().is_dark());
        let (_, empty_area) = ui.column().fill().center().children_with_response(|ui| {
            ui.text(msg).text_size(13.0).text_color(colors.tertiary);
        });
        return file_menu::area_context_menu(ui, &empty_area, "", !expanded.is_empty());
    }

    let mut action = None;
    let mut row_secondary = false;
    let list_resp = ui
        .list(rows.len())
        .row_height(skin::layout().nav_row)
        .fill()
        .show(|ui, index| match &rows[index] {
            TreeRow::Entry {
                entry,
                depth,
                expanded: is_expanded,
                loading: is_loading,
            } => {
                let (next, secondary) = ui.key(&entry.path, |ui| {
                    entry_row(ui, entry, *depth, *is_expanded, *is_loading)
                });
                row_secondary |= secondary;
                action = next.or(action.take());
            }
            TreeRow::Placeholder {
                parent,
                depth,
                label,
            } => {
                let (next, secondary) = ui.key(("placeholder", *parent, *label), |ui| {
                    placeholder_row(ui, parent, *depth, label, !expanded.is_empty())
                });
                row_secondary |= secondary;
                action = next.or(action.take());
            }
        });
    if !row_secondary {
        action = file_menu::area_context_menu(ui, &list_resp, "", !expanded.is_empty()).or(action);
    }
    action
}

fn flatten_tree<'a>(
    entries: &'a [WorkspaceEntry],
    children: &'a HashMap<String, Vec<WorkspaceEntry>>,
    expanded: &HashSet<String>,
    loading: &HashSet<String>,
    query: &str,
    depth: usize,
    out: &mut Vec<TreeRow<'a>>,
) {
    for entry in entries {
        let name_matches = query.is_empty() || entry.name.to_lowercase().contains(query);
        let is_expanded = entry.directory && expanded.contains(&entry.path);
        let is_loading = entry.directory && loading.contains(&entry.path);

        if query.is_empty() {
            out.push(TreeRow::Entry {
                entry,
                depth,
                expanded: is_expanded,
                loading: is_loading,
            });
            if is_expanded {
                if let Some(sub) = children.get(&entry.path) {
                    if sub.is_empty() && !is_loading {
                        out.push(TreeRow::Placeholder {
                            parent: &entry.path,
                            depth: depth + 1,
                            label: "空文件夹",
                        });
                    } else {
                        flatten_tree(sub, children, expanded, loading, query, depth + 1, out);
                    }
                } else if is_loading {
                    out.push(TreeRow::Placeholder {
                        parent: &entry.path,
                        depth: depth + 1,
                        label: "正在读取…",
                    });
                }
            }
        } else {
            let mut sub_rows = Vec::new();
            if entry.directory
                && let Some(sub) = children.get(&entry.path)
            {
                let sub_query = if name_matches { "" } else { query };
                flatten_tree(
                    sub,
                    children,
                    expanded,
                    loading,
                    sub_query,
                    depth + 1,
                    &mut sub_rows,
                );
            }
            if name_matches || !sub_rows.is_empty() {
                out.push(TreeRow::Entry {
                    entry,
                    depth,
                    expanded: is_expanded || !sub_rows.is_empty(),
                    loading: is_loading,
                });
                if is_expanded || !sub_rows.is_empty() {
                    out.extend(sub_rows);
                }
            }
        }
    }
}

fn indent_guides(ui: &mut Ui<'_>, depth: usize) {
    if depth == 0 {
        return;
    }
    let guide_color = skin::palette(ui.theme().is_dark()).border_subtle;
    let w = depth as f32 * INDENT_STEP;
    ui.canvas(w, skin::layout().nav_row)
        .passive()
        .paint(move |p| {
            let (_, h) = p.size();
            for level in 0..depth {
                let x = level as f32 * INDENT_STEP + 7.5;
                p.rect(Rect::new(x, 0.0, 1.0, h), guide_color);
            }
        });
}

fn entry_row(
    ui: &mut Ui<'_>,
    entry: &WorkspaceEntry,
    depth: usize,
    expanded: bool,
    loading: bool,
) -> (Option<FileAction>, bool) {
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    let (icon, icon_color) = entry_visual_expanded(entry, expanded, dark);
    let hovered = ui.local("file-row-hov", || false);
    let name_color = if entry.directory || hovered {
        colors.primary
    } else {
        colors.secondary
    };
    let (_, row) = ui
        .row()
        .w_fill()
        .h_fill()
        .px(layout.small)
        .gap(0.0)
        .items_center()
        .rounded(layout.tree_radius)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            indent_guides(ui, depth);
            // Leading tree chevron slot (14px wide; aligned spacer for files)
            ui.row().w(16.0).h_fill().center().children(|ui| {
                if entry.directory {
                    let chevron = if expanded {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    };
                    let tint = if expanded || hovered {
                        colors.secondary
                    } else {
                        colors.tertiary
                    };
                    ui.icon(chevron).size(12).text_color(tint).passive();
                }
            });
            ui.row()
                .fill()
                .pl(2.0)
                .gap(7.0)
                .items_center()
                .children(|ui| {
                    ui.icon(icon).size(15).text_color(icon_color).passive();
                    if entry.directory {
                        ui.text(&entry.name)
                            .text_size(13.5)
                            .text_color(name_color)
                            .truncate()
                            .w_fill();
                        if loading {
                            ui.text("…")
                                .text_size(12.0)
                                .text_color(colors.tertiary)
                                .no_shrink();
                        }
                    } else {
                        ui.text(&entry.name)
                            .text_size(13.5)
                            .text_color(name_color)
                            .truncate()
                            .w_fill();
                        if let Some(size) = entry.size {
                            ui.text(format_size(size))
                                .text_size(11.5)
                                .text_color(colors.tertiary)
                                .no_shrink();
                        }
                    }
                });
        });
    ui.local_mut("file-row-hov", || false, |h| *h = row.hovered());
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let menu_action = file_menu::entry_context_menu(ui, &row, entry, expanded);
    let action = menu_action.or_else(|| {
        row.clicked().then(|| {
            if entry.directory {
                FileAction::ToggleDir(entry.path.clone())
            } else {
                FileAction::OpenFile(entry.path.clone())
            }
        })
    });
    (action, row.secondary_clicked())
}

fn placeholder_row(
    ui: &mut Ui<'_>,
    parent: &str,
    depth: usize,
    label: &str,
    has_expanded: bool,
) -> (Option<FileAction>, bool) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (_, row) = ui
        .row()
        .w_fill()
        .h_fill()
        .px(layout.small)
        .gap(0.0)
        .items_center()
        .children_with_response(|ui| {
            indent_guides(ui, depth);
            ui.row().pl(20.0).items_center().children(|ui| {
                ui.text(label).text_size(12.0).text_color(colors.tertiary);
            });
        });
    let action = file_menu::area_context_menu(ui, &row, parent, has_expanded);
    (action, row.secondary_clicked())
}

pub fn text_preview(
    ui: &mut Ui<'_>,
    cwd: &str,
    path: &str,
    text: &str,
    wrap: &mut bool,
    error: &mut Option<String>,
) -> Option<String> {
    let layout = skin::layout();
    let mut open_browser = None;
    let abs = Path::new(cwd).join(path);
    ui.row()
        .w_fill()
        .items_center()
        .gap(layout.tiny)
        .children(|ui| {
            if is_html(path)
                && ui
                    .button("预览")
                    .icon(IconName::Globe)
                    .small()
                    .ghost()
                    .tooltip("浏览器预览")
                    .clicked()
            {
                open_browser = Some(path.to_owned());
            }
            if ui
                .button("换行")
                .small()
                .when(!*wrap, |b| b.ghost())
                .when(*wrap, |b| b.outline())
                .tooltip(if *wrap {
                    "关闭自动换行"
                } else {
                    "开启自动换行"
                })
                .clicked()
            {
                *wrap = !*wrap;
            }
            ui.spacer();
            if ui
                .button("复制内容")
                .icon(IconName::Copy)
                .icon_only()
                .small()
                .ghost()
                .tooltip("复制内容")
                .clicked()
            {
                ui.copy_text(text);
            }
            if ui
                .button(reveal_label())
                .icon(IconName::FolderOpen)
                .icon_only()
                .small()
                .ghost()
                .tooltip(reveal_label())
                .clicked()
                && let Err(err) = external::reveal_in_file_manager(&abs.to_string_lossy())
            {
                *error = Some(err);
            }
            if ui
                .button("系统打开")
                .icon(IconName::ExternalLink)
                .icon_only()
                .small()
                .ghost()
                .tooltip("系统打开")
                .clicked()
                && let Err(err) = open::that(&abs)
            {
                *error = Some(err.to_string());
            }
        });
    ui.key((path, *wrap), |ui| {
        super::source_view::render(ui, text, is_html(path), *wrap)
    });
    open_browser
}

pub fn is_html(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
}
