use cpui::{IconName, Response, Ui};

use super::file_icons::{is_audio, is_html, is_raster_image, is_video, open_dir_label, reveal_label};
use crate::files::WorkspaceEntry;

pub enum FileAction {
    ToggleDir(String),
    OpenFile(String),
    OpenSource(String),
    OpenExternal(String),
    Reveal(String),
    OpenCurrentDir,
    CopyRelative(String),
    CopyAbsolute(String),
    PromptCreate {
        parent: String,
        directory: bool,
    },
    PromptRename {
        path: String,
        name: String,
        directory: bool,
    },
    PromptDelete {
        path: String,
        name: String,
        directory: bool,
    },
    RefreshDir(String),
    CollapseAll,
}

pub fn entry_context_menu(
    ui: &mut Ui<'_>,
    row: &Response,
    entry: &WorkspaceEntry,
    expanded: bool,
) -> Option<FileAction> {
    ui.context_menu(row)
        .children(|ui| {
            let mut action = None;
            if entry.directory {
                let toggle_label = if expanded {
                    "折叠文件夹"
                } else {
                    "展开文件夹"
                };
                let toggle_icon = if expanded {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                };
                if ui.menu_item(toggle_label).icon(toggle_icon).clicked() {
                    action = Some(FileAction::ToggleDir(entry.path.clone()));
                }
                if ui.menu_item("新建文件…").icon(IconName::File).clicked() {
                    action = Some(FileAction::PromptCreate {
                        parent: entry.path.clone(),
                        directory: false,
                    });
                }
                if ui
                    .menu_item("新建文件夹…")
                    .icon(IconName::FolderPlus)
                    .clicked()
                {
                    action = Some(FileAction::PromptCreate {
                        parent: entry.path.clone(),
                        directory: true,
                    });
                }
                if ui.menu_item("刷新此目录").icon(IconName::Refresh).clicked() {
                    action = Some(FileAction::RefreshDir(entry.path.clone()));
                }
                ui.menu_separator();
                if ui
                    .menu_item(open_dir_label())
                    .icon(IconName::FolderOpen)
                    .clicked()
                {
                    action = Some(FileAction::OpenExternal(entry.path.clone()));
                }
                if ui
                    .menu_item(reveal_label())
                    .icon(IconName::Folder)
                    .clicked()
                {
                    action = Some(FileAction::Reveal(entry.path.clone()));
                }
            } else {
                if is_html(&entry.path) {
                    if ui.menu_item("浏览器预览").icon(IconName::Globe).clicked() {
                        action = Some(FileAction::OpenFile(entry.path.clone()));
                    }
                    if ui.menu_item("查看源码").icon(IconName::FileCode).clicked() {
                        action = Some(FileAction::OpenSource(entry.path.clone()));
                    }
                } else if is_video(&entry.path) {
                    if ui.menu_item("播放视频").icon(IconName::Play).clicked() {
                        action = Some(FileAction::OpenFile(entry.path.clone()));
                    }
                } else if is_audio(&entry.path) {
                    if ui.menu_item("播放音频").icon(IconName::Play).clicked() {
                        action = Some(FileAction::OpenFile(entry.path.clone()));
                    }
                } else if is_raster_image(&entry.path) {
                    if ui.menu_item("查看图像").icon(IconName::Image).clicked() {
                        action = Some(FileAction::OpenFile(entry.path.clone()));
                    }
                } else if ui.menu_item("打开预览").icon(IconName::FileText).clicked() {
                    action = Some(FileAction::OpenFile(entry.path.clone()));
                }
                if ui
                    .menu_item("用默认应用打开")
                    .icon(IconName::ExternalLink)
                    .clicked()
                {
                    action = Some(FileAction::OpenExternal(entry.path.clone()));
                }
                ui.menu_separator();
                if ui
                    .menu_item(reveal_label())
                    .icon(IconName::FolderOpen)
                    .clicked()
                {
                    action = Some(FileAction::Reveal(entry.path.clone()));
                }
            }
            if ui.menu_item("复制相对路径").icon(IconName::Copy).clicked() {
                action = Some(FileAction::CopyRelative(entry.path.clone()));
            }
            if ui.menu_item("复制绝对路径").icon(IconName::Copy).clicked() {
                action = Some(FileAction::CopyAbsolute(entry.path.clone()));
            }
            ui.menu_separator();
            if ui.menu_item("重命名…").icon(IconName::Edit).clicked() {
                action = Some(FileAction::PromptRename {
                    path: entry.path.clone(),
                    name: entry.name.clone(),
                    directory: entry.directory,
                });
            }
            if ui
                .menu_item("删除…")
                .icon(IconName::Trash)
                .danger()
                .clicked()
            {
                action = Some(FileAction::PromptDelete {
                    path: entry.path.clone(),
                    name: entry.name.clone(),
                    directory: entry.directory,
                });
            }
            action
        })
        .flatten()
}

pub fn area_context_menu(
    ui: &mut Ui<'_>,
    area: &Response,
    current_dir: &str,
    has_expanded: bool,
) -> Option<FileAction> {
    ui.context_menu(area)
        .children(|ui| {
            let mut action = None;
            if ui.menu_item("新建文件…").icon(IconName::File).clicked() {
                action = Some(FileAction::PromptCreate {
                    parent: current_dir.to_owned(),
                    directory: false,
                });
            }
            if ui
                .menu_item("新建文件夹…")
                .icon(IconName::FolderPlus)
                .clicked()
            {
                action = Some(FileAction::PromptCreate {
                    parent: current_dir.to_owned(),
                    directory: true,
                });
            }
            ui.menu_separator();
            if has_expanded
                && ui
                    .menu_item("全部折叠")
                    .icon(IconName::ChevronRight)
                    .clicked()
            {
                action = Some(FileAction::CollapseAll);
            }
            if ui
                .menu_item(open_dir_label())
                .icon(IconName::FolderOpen)
                .clicked()
            {
                action = Some(FileAction::OpenCurrentDir);
            }
            if ui.menu_item("刷新目录").icon(IconName::Refresh).clicked() {
                action = Some(FileAction::RefreshDir(current_dir.to_owned()));
            }
            action
        })
        .flatten()
}
