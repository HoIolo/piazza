use cpui::{CursorIcon, IconName, Ui};

use super::{
    file_change_collect::{FileChange, split_path},
    tool_icons::draw_diff,
};
use crate::skin;

pub fn render_header(ui: &mut Ui<'_>, changes: &[FileChange]) -> bool {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let has_add = changes.iter().any(|c| c.additions.is_some());
    let has_del = changes.iter().any(|c| c.deletions.is_some());
    let tot_add: u32 = changes.iter().filter_map(|c| c.additions).sum();
    let tot_del: u32 = changes.iter().filter_map(|c| c.deletions).sum();
    let mut open_review = false;
    ui.row()
        .w_fill()
        .px(layout.gutter)
        .py(layout.medium)
        .gap(10.0)
        .items_center()
        .children(|ui| {
            ui.row()
                .size(36.0, 36.0)
                .center()
                .rounded(layout.item_radius)
                .bg(colors.hover)
                .children(|ui| draw_diff(ui, 15.0, colors.secondary));
            ui.column().fill().gap(2.0).children(|ui| {
                ui.text(format!("已编辑 {} 个文件", changes.len()))
                    .text_size(14.0)
                    .font_medium()
                    .text_color(colors.primary);
                if has_add || has_del {
                    ui.row().gap(layout.small).children(|ui| {
                        if has_add {
                            ui.text(format!("+{tot_add}"))
                                .mono()
                                .text_size(13.0)
                                .text_color(colors.diff_add);
                        }
                        if has_del {
                            ui.text(format!("-{tot_del}"))
                                .mono()
                                .text_size(13.0)
                                .text_color(colors.diff_del);
                        }
                    });
                }
            });
            ui.row().gap(layout.small).items_center().children(|ui| {
                ui.row()
                    .h(30.0)
                    .px(layout.medium)
                    .gap(layout.small)
                    .items_center()
                    .rounded(layout.item_radius)
                    .hover(|s| s.bg(colors.hover))
                    .children(|ui| {
                        ui.icon(IconName::Undo)
                            .size(14)
                            .text_color(colors.secondary)
                            .passive();
                        ui.text("撤销")
                            .text_size(13.0)
                            .font_medium()
                            .text_color(colors.secondary);
                    });
                let (_, rev) = ui
                    .row()
                    .h(30.0)
                    .px(layout.medium)
                    .center()
                    .rounded(layout.item_radius)
                    .bg(colors.surface)
                    .border(1, colors.border)
                    .hover(|s| s.bg(colors.hover))
                    .children_with_response(|ui| {
                        ui.text("审核")
                            .text_size(13.0)
                            .font_medium()
                            .text_color(colors.primary);
                    });
                if rev.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                open_review = rev.clicked();
            });
        });
    open_review
}

pub enum FileRowAction {
    OpenReview,
    OpenPreview,
}

pub fn render_file_row(ui: &mut Ui<'_>, change: &FileChange, cwd: &str) -> Option<FileRowAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let (dir, name) = split_path(&change.path);
    let (_, row) = ui
        .row()
        .w_fill()
        .h(36.0)
        .px(layout.gutter)
        .gap(layout.small)
        .items_center()
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.row().fill().gap(0.0).children(|ui| {
                if !dir.is_empty() {
                    ui.text(dir).text_size(14.0).text_color(colors.tertiary);
                }
                ui.text(name)
                    .text_size(14.0)
                    .font_medium()
                    .text_color(colors.primary)
                    .truncate();
            });
            if let Some(a) = change.additions {
                ui.text(format!("+{a}"))
                    .mono()
                    .text_size(13.0)
                    .text_color(colors.diff_add);
            }
            if let Some(d) = change.deletions {
                ui.text(format!("-{d}"))
                    .mono()
                    .text_size(13.0)
                    .text_color(colors.diff_del);
            }
            if change.additions.is_none() && change.deletions.is_none() {
                ui.text("—")
                    .mono()
                    .text_size(13.0)
                    .text_color(colors.tertiary);
            }
        });
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let menu_act = ui
        .context_menu(&row)
        .children(|ui| {
            let abs = std::path::Path::new(cwd).join(&change.path);
            let abs_str = dunce::simplified(&abs).to_string_lossy().into_owned();
            let mut act = None;
            if ui.menu_item("查看改动").icon(IconName::GitBranch).clicked() {
                act = Some(FileRowAction::OpenReview);
            }
            if ui.menu_item("打开预览").icon(IconName::FileText).clicked() {
                act = Some(FileRowAction::OpenPreview);
            }
            if ui
                .menu_item("用默认应用打开")
                .icon(IconName::ExternalLink)
                .clicked()
            {
                let _ = crate::external::open_default(&abs);
            }
            ui.menu_separator();
            if ui
                .menu_item(crate::workspace::file_icons::reveal_label())
                .icon(IconName::FolderOpen)
                .clicked()
            {
                let _ = crate::external::reveal_in_file_manager(&abs_str);
            }
            if ui.menu_item("复制相对路径").icon(IconName::Copy).clicked() {
                ui.copy_text(&change.path.replace('\\', "/"));
            }
            if ui.menu_item("复制绝对路径").icon(IconName::Copy).clicked() {
                ui.copy_text(&abs_str);
            }
            act
        })
        .flatten();
    menu_act.or_else(|| row.clicked().then_some(FileRowAction::OpenReview))
}
