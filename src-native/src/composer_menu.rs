#[path = "composer_menu_icons.rs"]
mod icons;

use std::path::Path;

use cpui::{CursorIcon, Rect, Sizing, Ui};

pub use icons::MenuIcon;

use crate::skin;

pub fn source_tag(source: &str) -> Option<&'static str> {
    match source {
        "builtin" => Some("内置"),
        "skill" => Some("技能"),
        "prompt" => Some("模板"),
        "extension" => Some("扩展"),
        _ => None,
    }
}

/// Maps command name + Pi source (`builtin` / `skill` / `prompt` / `extension`) to a crisp
/// monochrome semantic glyph matching Piazza's native sidebar iconography.
pub fn command_icon(name: &str, source: &str) -> MenuIcon {
    let lower = name
        .strip_prefix("skill:")
        .unwrap_or(name)
        .to_ascii_lowercase();

    match lower.as_str() {
        "new" => return MenuIcon::Compose,
        "compact" => return MenuIcon::Compress,
        "swarm" | "蜂巢" => return MenuIcon::Hive,
        _ => {}
    }

    if source == "skill" || name.starts_with("skill:") {
        return MenuIcon::Layers;
    }
    if source == "prompt" {
        return MenuIcon::Document;
    }

    if lower == "run"
        || lower.starts_with("run-")
        || lower.ends_with("-run")
        || lower.contains("exec")
    {
        MenuIcon::Play
    } else if lower.contains("cost") || lower.contains("usage") || lower.contains("token") {
        MenuIcon::Usage
    } else if lower.contains("doctor") || lower.contains("diag") || lower.contains("health") {
        MenuIcon::Activity
    } else if lower.contains("watchdog") || lower.contains("guard") || lower.contains("trust") {
        MenuIcon::Shield
    } else if lower.contains("guide")
        || lower.contains("help")
        || lower.contains("doc")
        || lower.contains("learn")
    {
        MenuIcon::Book
    } else if lower.contains("refine") || lower.contains("polish") || lower.contains("style") {
        MenuIcon::Sliders
    } else if lower.contains("fleet") || lower.contains("swarm") || lower.contains("team") {
        MenuIcon::Server
    } else if lower.contains("agent") || lower.contains("worker") {
        MenuIcon::Terminal
    } else if lower.contains("review")
        || lower.contains("diff")
        || lower.contains("git")
        || lower.contains("branch")
    {
        MenuIcon::GitBranch
    } else if lower.contains("bug") || lower.contains("debug") || lower.contains("fix") {
        MenuIcon::Wrench
    } else if lower.contains("inspect") || lower.contains("preview") || lower.contains("view") {
        MenuIcon::Eye
    } else if lower.contains("test") || lower.contains("check") || lower.contains("verify") {
        MenuIcon::CheckCircle
    } else if lower.contains("plan") || lower.contains("todo") || lower.contains("task") {
        MenuIcon::ListCheck
    } else if lower.contains("memory") || lower.contains("history") || lower.contains("resume") {
        MenuIcon::Clock
    } else if lower.contains("boost") || lower.contains("fast") || lower.contains("quick") {
        MenuIcon::Bolt
    } else {
        MenuIcon::Package
    }
}

/// Maps workspace file names to clean monochrome extension-aware glyphs.
pub fn file_icon(name: &str) -> MenuIcon {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let lower = name.to_ascii_lowercase();

    if matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "bmp" | "avif"
    ) {
        return MenuIcon::FileImage;
    }
    if matches!(ext.as_str(), "md" | "mdx" | "txt" | "rst" | "log")
        || matches!(lower.as_str(), "readme" | "license" | "changelog")
    {
        return MenuIcon::Document;
    }
    if matches!(
        ext.as_str(),
        "json" | "toml" | "yaml" | "yml" | "ini" | "cfg" | "env"
    ) {
        return MenuIcon::FileBraces;
    }
    if matches!(ext.as_str(), "sh" | "bash" | "zsh" | "ps1" | "bat" | "cmd") {
        return MenuIcon::Terminal;
    }
    if matches!(
        ext.as_str(),
        "rs" | "html"
            | "htm"
            | "swift"
            | "rb"
            | "java"
            | "kt"
            | "ts"
            | "tsx"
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
            | "scss"
            | "less"
            | "sql"
            | "vue"
            | "svelte"
    ) {
        return MenuIcon::FileCode;
    }
    MenuIcon::FilePlain
}

pub fn attach_icon() -> MenuIcon {
    MenuIcon::Attach
}

pub fn session_icon() -> MenuIcon {
    MenuIcon::Clock
}

/// Compact section header matching native Codex / Linear floating command palettes.
pub fn section_header(ui: &mut Ui<'_>, title: &str, top_gap: bool) {
    let colors = skin::palette(ui.theme().is_dark());
    if top_gap {
        hairline(ui);
    }
    ui.row()
        .w_fill()
        .px(10.0)
        .pt(if top_gap { 6.0 } else { 5.0 })
        .pb(3.0)
        .children(|ui| {
            ui.text(title)
                .text_size(11.5)
                .font_medium()
                .text_color(colors.tertiary);
        });
}

pub fn hairline(ui: &mut Ui<'_>) {
    let border = skin::palette(ui.theme().is_dark()).border_subtle;
    ui.row().w_fill().px(8.0).py(3.0).children(|ui| {
        ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
            p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), border);
        });
    });
}

/// Clean native single-line command palette row with a colored status dot (for Swarm workers).
pub fn dot_row(
    ui: &mut Ui<'_>,
    dot: cpui::Color,
    title: &str,
    subtitle: Option<&str>,
    meta: Option<&str>,
    selected: bool,
) -> cpui::Response {
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    let active_bg = if dark {
        colors.selected
    } else {
        colors.sidebar_hover
    };
    let (_, resp) = ui
        .row()
        .w_fill()
        .h(32.0)
        .px(8.0)
        .gap(9.0)
        .rounded(layout.item_radius)
        .items_center()
        .when(selected, |c| c.bg(active_bg))
        .hover(|s| s.bg(active_bg))
        .children_with_response(|ui| {
            ui.row().size(16.0, 16.0).center().children(|ui| {
                ui.canvas(7.0, 7.0).passive().paint(move |p| {
                    p.rounded(Rect::new(0.0, 0.0, 7.0, 7.0), 3.5, dot);
                });
            });
            ui.row().max_w(220.0).children(|ui| {
                ui.text(title)
                    .text_size(13.0)
                    .font_medium()
                    .text_color(colors.primary)
                    .truncate()
                    .no_shrink();
            });
            if let Some(sub) = subtitle.filter(|s| !s.trim().is_empty()) {
                ui.text(sub)
                    .text_size(12.0)
                    .text_color(colors.tertiary)
                    .truncate()
                    .w_fill();
            } else {
                ui.spacer();
            }
            if let Some(label) = meta.filter(|t| !t.is_empty()) {
                ui.text(label)
                    .text_size(11.0)
                    .text_color(colors.tertiary)
                    .no_shrink();
            }
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp
}

/// Clean native single-line command palette row:
/// bare 16×16 1px-stroke monochrome glyph + uncrushed title + muted description + optional quiet meta.
pub fn row(
    ui: &mut Ui<'_>,
    icon: MenuIcon,
    title: &str,
    subtitle: Option<&str>,
    meta: Option<&str>,
    selected: bool,
) -> cpui::Response {
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    let active_bg = if dark {
        colors.selected
    } else {
        colors.sidebar_hover
    };
    let icon_fg = if selected {
        colors.primary
    } else {
        colors.secondary
    };
    let (_, resp) = ui
        .row()
        .w_fill()
        .h(32.0)
        .px(8.0)
        .gap(9.0)
        .rounded(layout.item_radius)
        .items_center()
        .when(selected, |c| c.bg(active_bg))
        .hover(|s| s.bg(active_bg))
        .children_with_response(|ui| {
            icon.show(ui, icon_fg);
            // Keep title intact up to 220px so long descriptions never crush `/command` names.
            ui.row().max_w(220.0).children(|ui| {
                ui.text(title)
                    .text_size(13.0)
                    .font_medium()
                    .text_color(colors.primary)
                    .truncate()
                    .no_shrink();
            });
            if let Some(sub) = subtitle.filter(|s| !s.trim().is_empty()) {
                ui.text(sub)
                    .text_size(12.0)
                    .text_color(colors.tertiary)
                    .truncate()
                    .w_fill();
            } else {
                ui.spacer();
            }
            if let Some(label) = meta.filter(|t| !t.is_empty()) {
                ui.text(label)
                    .text_size(11.0)
                    .text_color(colors.tertiary)
                    .no_shrink();
            }
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp
}

/// Minimal keyboard shortcut footer anchored at the bottom of the popover.
pub fn footer_hints(ui: &mut Ui<'_>, pairs: &[(&str, &str)]) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row().w_fill().px(4.0).pt(3.0).children(|ui| {
        ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
            p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), colors.border_subtle);
        });
    });
    ui.row()
        .w_fill()
        .px(10.0)
        .pt(5.0)
        .pb(3.0)
        .gap(12.0)
        .items_center()
        .children(|ui| {
            for (key, label) in pairs {
                ui.row().gap(4.0).items_center().children(|ui| {
                    ui.row()
                        .px(4.5)
                        .py(1.0)
                        .rounded(4.0)
                        .border(1, colors.border_subtle)
                        .children(|ui| {
                            ui.text(*key)
                                .mono()
                                .text_size(10.0)
                                .text_color(colors.secondary)
                                .no_shrink();
                        });
                    ui.text(*label)
                        .text_size(11.0)
                        .text_color(colors.tertiary)
                        .no_shrink();
                });
            }
        });
}
