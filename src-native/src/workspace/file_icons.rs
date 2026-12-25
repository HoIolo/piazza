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
    let colors = skin::palette(dark);
    let syntax = skin::syntax(dark);
    let ext = Path::new(&entry.name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let lower_name = entry.name.to_ascii_lowercase();
    if matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "bmp" | "avif"
    ) {
        return (IconName::Image, colors.diff_add);
    }
    if matches!(ext.as_str(), "rs" | "html" | "htm" | "swift" | "rb" | "java" | "kt") {
        return (IconName::FileCode, syntax.literal);
    }
    if matches!(
        ext.as_str(),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py" | "go" | "c" | "cc" | "cpp" | "h"
            | "hpp" | "cs" | "css" | "sql" | "zig" | "lua" | "php"
    ) {
        return (IconName::FileCode, syntax.name);
    }
    if matches!(ext.as_str(), "vue" | "svelte" | "scss" | "less" | "sh" | "bash" | "zsh" | "ps1" | "bat" | "cmd") {
        return (IconName::FileCode, syntax.keyword);
    }
    if matches!(ext.as_str(), "json" | "toml" | "yaml" | "yml" | "xml" | "ini" | "cfg" | "env" | "lock" | "csv") {
        return (IconName::FileCode, syntax.attribute);
    }
    if matches!(ext.as_str(), "md" | "mdx" | "txt" | "rst" | "log")
        || matches!(lower_name.as_str(), "readme" | "license" | "changelog" | "makefile" | "dockerfile")
    {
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
