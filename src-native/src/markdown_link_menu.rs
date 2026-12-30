use std::path::Path;

use cpui::{IconName, Response, Ui};

use crate::{
    external, files,
    markdown_media::{self, is_web_url, resolve_local_path},
    workspace::file_icons::{
        is_audio, is_html, is_raster_image, is_video, open_dir_label, reveal_label,
    },
};

const MAX_COPY_CONTENT_BYTES: u64 = 512 * 1024;

pub enum InlineAction {
    OpenLink(String),
    OpenWorkspaceFile(String),
}

/// Right-click context menu for Markdown links (local files, directories, and web URLs).
pub fn link_context_menu(
    ui: &mut Ui<'_>,
    resp: &Response,
    dest: &str,
    cwd: &str,
) -> Option<InlineAction> {
    ui.context_menu(resp)
        .children(|ui| {
            let trimmed = dest.trim();
            if is_web_url(trimmed) {
                if ui
                    .menu_item("在默认浏览器中打开")
                    .icon(IconName::ExternalLink)
                    .clicked()
                {
                    let _ = open::that_detached(trimmed);
                }
                if ui.menu_item("复制链接").icon(IconName::Copy).clicked() {
                    ui.copy_text(trimmed);
                }
                return None;
            }
            local_target_menu_items(ui, trimmed, cwd)
        })
        .flatten()
}

/// Returns whether an inline code token resolves to an existing local file or directory.
pub fn is_existing_local_code(code: &str, cwd: &str) -> bool {
    let trimmed = code.trim();
    looks_like_path(trimmed)
        && resolve_local_path(trimmed, cwd).is_some_and(|r| r.abs.exists())
}

/// Right-click context menu for inline code pills. When the text resolves to an existing
/// local file or directory, shows full file/folder actions; otherwise offers copying the code.
pub fn code_context_menu(
    ui: &mut Ui<'_>,
    resp: &Response,
    code: &str,
    cwd: &str,
) -> Option<InlineAction> {
    ui.context_menu(resp)
        .children(|ui| {
            let trimmed = code.trim();
            if looks_like_path(trimmed)
                && let Some(resolved) = resolve_local_path(trimmed, cwd)
                && resolved.abs.exists()
            {
                return local_target_menu_items(ui, trimmed, cwd);
            }
            if ui.menu_item("复制").icon(IconName::Copy).clicked() {
                ui.copy_text(code);
            }
            None
        })
        .flatten()
}

/// Right-click context menu for an already-known local file or directory path.
pub fn path_context_menu(
    ui: &mut Ui<'_>,
    resp: &Response,
    abs: &Path,
    rel_in_cwd: Option<&str>,
) -> Option<InlineAction> {
    ui.context_menu(resp)
        .children(|ui| render_local_items(ui, abs, rel_in_cwd))
        .flatten()
}

fn local_target_menu_items(ui: &mut Ui<'_>, raw: &str, cwd: &str) -> Option<InlineAction> {
    let Some(resolved) = resolve_local_path(raw, cwd) else {
        if ui.menu_item("复制路径").icon(IconName::Copy).clicked() {
            ui.copy_text(raw);
        }
        return None;
    };
    render_local_items(ui, &resolved.abs, resolved.rel_in_cwd.as_deref())
}

fn render_local_items(
    ui: &mut Ui<'_>,
    abs: &Path,
    rel_in_cwd: Option<&str>,
) -> Option<InlineAction> {
    let display = dunce::simplified(abs).to_string_lossy().into_owned();
    let meta = std::fs::metadata(abs).ok();
    let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
    let is_file = meta.as_ref().is_some_and(|m| m.is_file());
    let mut action = None;

    if is_dir {
        if ui
            .menu_item(open_dir_label())
            .icon(IconName::FolderOpen)
            .clicked()
        {
            let _ = external::open_default(abs);
        }
        if ui
            .menu_item(reveal_label())
            .icon(IconName::Folder)
            .clicked()
        {
            let _ = external::reveal_in_file_manager(&display);
        }
        ui.menu_separator();
        if ui.menu_item("复制路径").icon(IconName::Copy).clicked() {
            ui.copy_text(&display);
        }
        return None;
    }

    if is_file {
        let name = abs.to_string_lossy();
        if is_raster_image(&name) {
            if ui.menu_item("查看图像").icon(IconName::Image).clicked() {
                let _ = markdown_media::open_image_in_lightbox(abs);
            }
        } else if let Some(rel) = rel_in_cwd {
            let (label, icon) = if is_video(rel) {
                ("播放视频", IconName::Play)
            } else if is_audio(rel) {
                ("播放音频", IconName::Play)
            } else if is_html(rel) {
                ("浏览器预览", IconName::Globe)
            } else {
                ("打开预览", IconName::FileText)
            };
            if ui.menu_item(label).icon(icon).clicked() {
                action = Some(InlineAction::OpenWorkspaceFile(rel.to_owned()));
            }
        }
        if ui
            .menu_item("用默认应用打开")
            .icon(IconName::ExternalLink)
            .clicked()
        {
            let _ = external::open_default(abs);
        }
        ui.menu_separator();
        if ui
            .menu_item(reveal_label())
            .icon(IconName::FolderOpen)
            .clicked()
        {
            let _ = external::reveal_in_file_manager(&display);
        }
        if ui.menu_item("复制路径").icon(IconName::Copy).clicked() {
            ui.copy_text(&display);
        }
        let copyable_text = meta.as_ref().is_some_and(|m| m.len() <= MAX_COPY_CONTENT_BYTES)
            && !is_video(&name)
            && !is_audio(&name)
            && !is_raster_image(&name);
        if copyable_text
            && ui.menu_item("复制文件内容").icon(IconName::FileText).clicked()
            && let Ok(content) = files::read_any_file(&display)
        {
            ui.copy_text(&content);
        }
        return action;
    }

    if ui.menu_item("复制路径").icon(IconName::Copy).clicked() {
        ui.copy_text(&display);
    }
    None
}

fn looks_like_path(s: &str) -> bool {
    if s.is_empty() || s.contains('\n') || s.len() > 1024 {
        return false;
    }
    if s.starts_with('/')
        || s.starts_with("~/")
        || s.starts_with("./")
        || s.starts_with("../")
        || s.starts_with("file://")
        || s.starts_with(r"\\")
    {
        return true;
    }
    let b = s.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\') {
        return true;
    }
    s.contains('/') || s.contains('\\') || Path::new(s).extension().is_some()
}
