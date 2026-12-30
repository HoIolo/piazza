use std::path::Path;

use cpui::{Color, IconName};

use crate::{files::WorkspaceEntry, skin};

pub fn folder_color(dark: bool) -> Color {
    if dark {
        Color::hex(0xe2ad52)
    } else {
        Color::hex(0xcf891c)
    }
}

pub fn is_html(path: &str) -> bool {
    ext_matches(path, &["html", "htm"])
}

pub fn is_video(path: &str) -> bool {
    ext_matches(path, &["mp4", "m4v", "mov", "webm", "ogv", "mkv", "avi"])
}

pub fn is_audio(path: &str) -> bool {
    ext_matches(path, &["mp3", "wav", "m4a", "aac", "ogg", "flac"])
}

pub fn is_raster_image(path: &str) -> bool {
    ext_matches(path, &["png", "jpg", "jpeg"])
}

pub fn ext_upper(path: &str) -> Option<String> {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .map(str::to_ascii_uppercase)
}

fn ext_matches(path: &str, exts: &[&str]) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| exts.iter().any(|cand| e.eq_ignore_ascii_case(cand)))
}

/// Visual icon and semantic tint distinguishing directories and file categories at a glance.
#[cfg(test)]
pub fn entry_visual(entry: &WorkspaceEntry, dark: bool) -> (IconName, Color) {
    entry_visual_expanded(entry, false, dark)
}

pub fn entry_visual_expanded(
    entry: &WorkspaceEntry,
    expanded: bool,
    dark: bool,
) -> (IconName, Color) {
    if entry.directory {
        let icon = if expanded {
            IconName::FolderOpen
        } else {
            IconName::Folder
        };
        return (icon, folder_color(dark));
    }
    file_visual_for_name(&entry.name, dark)
}

pub fn file_visual_for_name(name: &str, dark: bool) -> (IconName, Color) {
    let colors = skin::palette(dark);
    let syntax = skin::syntax(dark);
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let lower_name = name.to_ascii_lowercase();
    if matches!(
        ext.as_str(),
        "mp4" | "m4v" | "mov" | "webm" | "ogv" | "mkv" | "avi"
    ) {
        return (IconName::FileVideo, colors.blue_link);
    }
    if matches!(ext.as_str(), "mp3" | "wav" | "m4a" | "aac" | "ogg" | "flac") {
        return (IconName::FileAudio, syntax.keyword);
    }
    if matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "bmp" | "avif"
    ) {
        return (IconName::Image, colors.diff_add);
    }
    if matches!(
        ext.as_str(),
        "zip" | "tar" | "gz" | "tgz" | "7z" | "rar" | "dmg" | "pkg" | "xz" | "bz2"
    ) {
        return (IconName::FileArchive, syntax.attribute);
    }
    if matches!(
        ext.as_str(),
        "rs" | "html" | "htm" | "swift" | "rb" | "java" | "kt"
    ) {
        return (IconName::FileCode, syntax.literal);
    }
    if matches!(
        ext.as_str(),
        "ts" | "tsx"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "py"
            | "go"
            | "c"
            | "cc"
            | "cpp"
            | "h"
            | "hpp"
            | "cs"
            | "css"
            | "sql"
            | "zig"
            | "lua"
            | "php"
    ) {
        return (IconName::FileCode, syntax.name);
    }
    if matches!(
        ext.as_str(),
        "vue" | "svelte" | "scss" | "less" | "sh" | "bash" | "zsh" | "ps1" | "bat" | "cmd"
    ) {
        return (IconName::FileCode, syntax.keyword);
    }
    if matches!(
        ext.as_str(),
        "json" | "toml" | "yaml" | "yml" | "xml" | "ini" | "cfg" | "env" | "lock" | "csv"
    ) {
        return (IconName::FileCode, syntax.attribute);
    }
    if matches!(
        ext.as_str(),
        "md" | "mdx" | "txt" | "rst" | "log" | "pdf" | "doc" | "docx"
    ) || matches!(
        lower_name.as_str(),
        "readme" | "license" | "changelog" | "makefile" | "dockerfile"
    ) {
        return (IconName::FileText, colors.secondary);
    }
    (IconName::File, colors.tertiary)
}

pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MB {
        let kb = b / KB;
        if kb < 10.0 {
            format!("{kb:.1} KB")
        } else {
            format!("{kb:.0} KB")
        }
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.1} GB", b / GB)
    }
}

pub fn reveal_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "在访达中显示"
    } else {
        "在资源管理器中显示"
    }
}

pub fn open_dir_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "在访达中打开"
    } else {
        "在资源管理器中打开"
    }
}
