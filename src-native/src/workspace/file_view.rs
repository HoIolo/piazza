use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use cpui::{Bitmap, CursorIcon, IconName, Rect, Side, Ui};

pub use super::file_icons::is_html;
use super::{
    file_icons::{
        entry_visual_expanded, ext_upper, file_visual_for_name, format_size, open_dir_label,
        reveal_label,
    },
    file_menu::{self, FileAction},
};
use crate::{
    external,
    files::WorkspaceEntry,
    image_lightbox::{self, LightboxImage},
    skin,
};

const INDENT_STEP: f32 = 16.0;

pub enum HeaderEvent {
    BackToTree,
    OpenInFileManager,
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
                    .tooltip("返回文件列表")
                    .tooltip_side(Side::Top)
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
                    .button(open_dir_label())
                    .icon(IconName::FolderOpen)
                    .icon_only()
                    .small()
                    .ghost()
                    .tooltip(open_dir_label())
                    .clicked()
                {
                    event = Some(HeaderEvent::OpenInFileManager);
                }
                if ui
                    .button("新建文件")
                    .icon(IconName::File)
                    .icon_only()
                    .small()
                    .ghost()
                    .tooltip("新建文件")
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
                    .tooltip("新建文件夹")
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
                    .tooltip("刷新目录")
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

fn row_quick_btn(ui: &mut Ui<'_>, icon: IconName, label: &str) -> cpui::Response {
    let colors = skin::palette(ui.theme().is_dark());
    let hov = ui.local(("file-qbtn-hov", label), || false);
    let tint_t = ui.animate_curve(
        ("file-qbtn-tint", label),
        f32::from(hov),
        crate::skin_tokens::motion_factor("dur-fast"),
        crate::chat_ui::motion::ease,
    );
    let icon_color = colors.secondary.mix(colors.primary, tint_t);
    let (_, resp) = ui
        .row()
        .size(22.0, 22.0)
        .center()
        .rounded(5.0)
        .hover(|s| s.bg(colors.selected))
        .as_button(label, None)
        .children_with_response(|ui| {
            ui.icon(icon).size(13).text_color(icon_color).passive();
        });
    if resp.hovered() != hov {
        ui.local_mut(("file-qbtn-hov", label), || false, |h| *h = resp.hovered());
        ui.request_repaint();
    }
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
        ui.tooltip(&resp, label);
    }
    resp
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
    let actions_alpha = ui.animate_curve(
        "file-row-actions",
        f32::from(hovered),
        crate::skin_tokens::motion_factor("dur-fast"),
        crate::chat_ui::motion::ease,
    );
    let name_color = if entry.directory {
        colors.primary
    } else {
        colors.secondary.mix(colors.primary, actions_alpha)
    };
    let mut quick_action = None;
    let mut quick_secondary = false;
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
            // Leading tree chevron slot (16px wide; aligned spacer for files)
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
                    } else if actions_alpha > 0.02 {
                        ui.row()
                            .gap(2.0)
                            .items_center()
                            .opacity(actions_alpha)
                            .offset((1.0 - actions_alpha) * 4.0, 0.0)
                            .children(|ui| {
                                if entry.directory {
                                    let open_btn =
                                        row_quick_btn(ui, IconName::FolderOpen, open_dir_label());
                                    if open_btn.clicked() {
                                        quick_action =
                                            Some(FileAction::OpenExternal(entry.path.clone()));
                                    }
                                    quick_secondary |= open_btn.secondary_clicked();
                                } else {
                                    let ext_btn =
                                        row_quick_btn(ui, IconName::ExternalLink, "用默认应用打开");
                                    if ext_btn.clicked() {
                                        quick_action =
                                            Some(FileAction::OpenExternal(entry.path.clone()));
                                    }
                                    quick_secondary |= ext_btn.secondary_clicked();
                                    let rev_btn =
                                        row_quick_btn(ui, IconName::FolderOpen, reveal_label());
                                    if rev_btn.clicked() {
                                        quick_action = Some(FileAction::Reveal(entry.path.clone()));
                                    }
                                    quick_secondary |= rev_btn.secondary_clicked();
                                }
                            });
                    } else if let Some(size) = entry.size {
                        ui.text(format_size(size))
                            .text_size(11.5)
                            .text_color(colors.tertiary)
                            .no_shrink();
                    }
                });
        });
    if row.hovered() != hovered {
        ui.local_mut("file-row-hov", || false, |h| *h = row.hovered());
        ui.request_repaint();
    }
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if quick_secondary {
        ui.open_context_menu(&row);
    }
    let menu_action = file_menu::entry_context_menu(ui, &row, entry, expanded);
    let action = quick_action.or(menu_action).or_else(|| {
        row.clicked().then(|| {
            if entry.directory {
                FileAction::ToggleDir(entry.path.clone())
            } else {
                FileAction::OpenFile(entry.path.clone())
            }
        })
    });
    (action, row.secondary_clicked() || quick_secondary)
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
                .button("用默认应用打开")
                .icon(IconName::ExternalLink)
                .icon_only()
                .small()
                .ghost()
                .tooltip("用默认应用打开")
                .clicked()
                && let Err(err) = external::open_default(&abs)
            {
                *error = Some(err);
            }
        });
    ui.key((path, *wrap), |ui| {
        super::source_view::render(ui, text, is_html(path), *wrap)
    });
    open_browser
}

pub fn media_preview_bar(
    ui: &mut Ui<'_>,
    abs: &Path,
    path: &str,
    size: u64,
    is_video: bool,
    error: &mut Option<String>,
) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let kind_tag = ext_upper(path).unwrap_or_else(|| {
        if is_video {
            "VIDEO".into()
        } else {
            "AUDIO".into()
        }
    });
    let meta = format!("{kind_tag} · {}", format_size(size));
    let avail = ui.available_width();
    let compact_reveal = avail < 360.0;
    let compact_open = avail < 310.0;
    ui.row()
        .w_fill()
        .py(2.0)
        .gap(layout.tiny)
        .items_center()
        .children(|ui| {
            ui.row()
                .px(8.0)
                .py(3.0)
                .gap(5.0)
                .items_center()
                .rounded(6.0)
                .bg(colors.hover)
                .children(|ui| {
                    ui.icon(if is_video {
                        IconName::FileVideo
                    } else {
                        IconName::FileAudio
                    })
                    .size(13)
                    .text_color(colors.secondary)
                    .passive();
                    ui.text(&meta)
                        .text_size(11.5)
                        .text_color(colors.secondary)
                        .no_shrink();
                });
            ui.spacer();
            if ui
                .button(reveal_label())
                .icon(IconName::FolderOpen)
                .when(compact_reveal, |b| b.icon_only())
                .small()
                .ghost()
                .tooltip(reveal_label())
                .tooltip_side(Side::Top)
                .clicked()
                && let Err(err) = external::reveal_in_file_manager(&abs.to_string_lossy())
            {
                *error = Some(err);
            }
            if ui
                .button(if compact_open {
                    "打开"
                } else {
                    "用默认应用打开"
                })
                .icon(IconName::ExternalLink)
                .small()
                .outline()
                .tooltip("用默认应用打开")
                .tooltip_side(Side::Top)
                .clicked()
                && let Err(err) = external::open_default(abs)
            {
                *error = Some(err);
            }
        });
}

pub fn image_preview(
    ui: &mut Ui<'_>,
    abs: &Path,
    path: &str,
    size: u64,
    bitmap: &Bitmap,
    raw_bytes: &[u8],
    error: &mut Option<String>,
) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (sw, sh) = bitmap.size();
    let meta = format!("{sw}×{sh} · {}", format_size(size));
    let compact = ui.available_width() < 360.0;
    let mut open_lightbox = false;
    ui.row()
        .w_fill()
        .py(2.0)
        .gap(layout.tiny)
        .items_center()
        .children(|ui| {
            ui.text(&meta)
                .text_size(11.5)
                .text_color(colors.tertiary)
                .no_shrink();
            ui.spacer();
            if ui
                .button("放大查看")
                .icon(IconName::Image)
                .when(compact, |b| b.icon_only())
                .small()
                .ghost()
                .tooltip("放大查看")
                .clicked()
            {
                open_lightbox = true;
            }
            if ui
                .button(reveal_label())
                .icon(IconName::FolderOpen)
                .when(compact, |b| b.icon_only())
                .small()
                .ghost()
                .tooltip(reveal_label())
                .clicked()
                && let Err(err) = external::reveal_in_file_manager(&abs.to_string_lossy())
            {
                *error = Some(err);
            }
            if ui
                .button("用默认应用打开")
                .icon(IconName::ExternalLink)
                .small()
                .outline()
                .tooltip("用默认应用打开")
                .clicked()
                && let Err(err) = external::open_default(abs)
            {
                *error = Some(err);
            }
        });
    let avail_w = (ui.available_width() - 24.0).clamp(120.0, 720.0);
    let max_h = 460.0_f32;
    let scale = if sw > 0 && sh > 0 {
        (avail_w / sw as f32).min(max_h / sh as f32).min(1.0)
    } else {
        1.0
    };
    let disp_w = (sw as f32 * scale).round().max(32.0);
    let disp_h = (sh as f32 * scale).round().max(32.0);
    ui.column()
        .fill()
        .rounded(layout.item_radius)
        .bg(colors.canvas.alpha(1.0))
        .border(1, colors.border_subtle)
        .center()
        .p(layout.medium)
        .children(|ui| {
            let (_, resp) = ui
                .row()
                .size(disp_w, disp_h)
                .rounded(layout.item_radius)
                .overflow_hidden()
                .as_button("放大查看图像", None)
                .children_with_response(|ui| {
                    ui.image(bitmap).size(disp_w, disp_h).passive();
                });
            if resp.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if resp.clicked() {
                open_lightbox = true;
            }
        });
    if open_lightbox {
        let name = Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_owned());
        image_lightbox::open(
            vec![LightboxImage {
                name,
                bitmap: bitmap.clone(),
                raw_bytes: raw_bytes.to_vec(),
            }],
            0,
        );
    }
}

pub fn unsupported_preview(
    ui: &mut Ui<'_>,
    abs: &Path,
    path: &str,
    size: Option<u64>,
    reason: &str,
    error: &mut Option<String>,
) {
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    let name = Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_owned());
    let (icon, icon_color) = file_visual_for_name(&name, dark);
    let subtitle = match (ext_upper(&name), size) {
        (Some(ext), Some(sz)) => format!("{ext} · {}", format_size(sz)),
        (None, Some(sz)) => format_size(sz),
        (Some(ext), None) => ext,
        (None, None) => String::new(),
    };
    ui.column()
        .fill()
        .rounded(layout.item_radius)
        .bg(colors.canvas.alpha(1.0))
        .border(1, colors.border_subtle)
        .center()
        .p(layout.gutter)
        .children(|ui| {
            ui.column()
                .max_w(340.0)
                .items_center()
                .gap(layout.medium)
                .children(|ui| {
                    ui.row()
                        .size(48.0, 48.0)
                        .center()
                        .rounded(12.0)
                        .bg(colors.hover)
                        .children(|ui| {
                            ui.icon(icon).size(24).text_color(icon_color).passive();
                        });
                    ui.column()
                        .w_fill()
                        .items_center()
                        .gap(4.0)
                        .children(|ui| {
                            ui.text(&name)
                                .text_size(14.0)
                                .font_medium()
                                .text_color(colors.primary)
                                .text_align(cpui::Align::Center)
                                .w_fill();
                            if !subtitle.is_empty() {
                                ui.text(&subtitle)
                                    .text_size(12.0)
                                    .text_color(colors.tertiary);
                            }
                            ui.text(reason)
                                .text_size(12.5)
                                .text_color(colors.secondary)
                                .text_align(cpui::Align::Center)
                                .w_fill();
                        });
                    ui.row()
                        .gap(layout.small)
                        .items_center()
                        .children(|ui| {
                            if ui
                                .button("用默认应用打开")
                                .icon(IconName::ExternalLink)
                                .primary()
                                .small()
                                .clicked()
                                && let Err(err) = external::open_default(abs)
                            {
                                *error = Some(err);
                            }
                            if ui
                                .button(reveal_label())
                                .icon(IconName::FolderOpen)
                                .outline()
                                .small()
                                .clicked()
                                && let Err(err) =
                                    external::reveal_in_file_manager(&abs.to_string_lossy())
                            {
                                *error = Some(err);
                            }
                        });
                });
        });
}
