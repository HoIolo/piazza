use std::path::Path;

use cpui::{CursorIcon, IconName, Ui};
use serde::{Deserialize, Serialize};

use crate::{
    chat::same_path,
    chat_ui::motion,
    composer_menu,
    skin,
};

pub const MAX_REFS: usize = 6;
pub const WIRE_PREFIX: &str = "引用会话：";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRef {
    pub title: String,
    #[serde(default)]
    pub project: String,
    pub path: String,
}

impl SessionRef {
    pub fn estimated_bytes(&self) -> usize {
        self.title.capacity() + self.project.capacity() + self.path.capacity()
    }
}

pub fn add_ref(refs: &mut Vec<SessionRef>, item: SessionRef) {
    if item.path.trim().is_empty() {
        return;
    }
    if refs.iter().any(|existing| same_path(&existing.path, &item.path)) {
        return;
    }
    if refs.len() >= MAX_REFS {
        return;
    }
    refs.push(item);
}

pub fn format_wire_line(item: &SessionRef) -> String {
    let payload = serde_json::to_string(item).unwrap_or_else(|_| {
        format!(
            "{{\"title\":{},\"project\":{},\"path\":{}}}",
            serde_json::to_string(&item.title).unwrap_or_else(|_| "\"\"".into()),
            serde_json::to_string(&item.project).unwrap_or_else(|_| "\"\"".into()),
            serde_json::to_string(&item.path).unwrap_or_else(|_| "\"\"".into()),
        )
    });
    format!("{WIRE_PREFIX}{payload}")
}

pub fn parse_wire_line(trimmed: &str) -> Option<SessionRef> {
    let raw = trimmed.strip_prefix(WIRE_PREFIX)?;
    let parsed: SessionRef = serde_json::from_str(raw).ok()?;
    (!parsed.path.trim().is_empty()).then_some(parsed)
}

pub fn compose_prompt(draft: &str, refs: &[SessionRef]) -> String {
    if refs.is_empty() {
        return draft.to_owned();
    }
    let mut parts: Vec<String> = refs.iter().map(format_wire_line).collect();
    let trimmed = draft.trim();
    if !trimmed.is_empty() {
        parts.push(draft.to_owned());
    }
    parts.join("\n\n")
}

/// Restores a previously composed prompt back into composer `draft` and `session_refs`
/// (used when a send fails or a waking prompt is cancelled before dispatch).
pub fn restore_into(draft: &mut String, refs: &mut Vec<SessionRef>, composed: &str) {
    let mut kept_parts = Vec::new();
    for part in composed.split("\n\n") {
        if let Some(session_ref) = parse_wire_line(part.trim()) {
            add_ref(refs, session_ref);
        } else if !part.is_empty() {
            kept_parts.push(part);
        }
    }
    if draft.is_empty() {
        *draft = kept_parts.join("\n\n");
    }
}

/// Highlighted wrapped session-reference pills rendered inside the composer above the draft editor.
pub fn render_tray(
    ui: &mut Ui<'_>,
    refs: &mut Vec<SessionRef>,
    cwd: &str,
    has_images_above: bool,
) {
    let mut remove_idx = None;
    let current_proj = Path::new(cwd)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    ui.reveal_height("composer-session-refs", !refs.is_empty(), motion::ease, |ui| {
        if refs.is_empty() {
            return;
        }
        let dark = ui.theme().is_dark();
        let (layout, colors) = (skin::layout(), skin::palette(dark));
        let top_pad = if has_images_above {
            layout.tiny
        } else {
            layout.medium
        };
        let chip_bg = colors.blue.alpha(if dark { 0.18 } else { 0.11 });
        let chip_bg_hover = colors.blue.alpha(if dark { 0.25 } else { 0.16 });
        let chip_border = colors.blue.alpha(if dark { 0.44 } else { 0.32 });
        let chip_border_hover = colors.blue.alpha(if dark { 0.62 } else { 0.48 });
        let accent_fg = colors.badge_input_text;

        ui.flow()
            .w_fill()
            .pt(top_pad)
            .px(layout.gutter)
            .pb(layout.tiny)
            .gap(6.0)
            .children(|ui| {
                for (idx, item) in refs.iter().enumerate() {
                    let show_project = !item.project.is_empty()
                        && !item.project.eq_ignore_ascii_case(current_proj);
                    let display_title = if item.title.trim().is_empty() {
                        "未命名会话"
                    } else {
                        item.title.as_str()
                    };
                    ui.key(&item.path, |ui| {
                        ui.row()
                            .px(9.0)
                            .py(4.0)
                            .gap(6.0)
                            .items_center()
                            .rounded(layout.item_radius)
                            .bg(chip_bg)
                            .border(1, chip_border)
                            .hover(|s| s.bg(chip_bg_hover).border(1, chip_border_hover))
                            .children(|ui| {
                                composer_menu::session_icon().show(ui, accent_fg);
                                ui.row()
                                    .max_w(240.0)
                                    .gap(4.0)
                                    .items_center()
                                    .children(|ui| {
                                        ui.text(format!("@{display_title}"))
                                            .text_size(12.5)
                                            .font_medium()
                                            .text_color(accent_fg)
                                            .truncate();
                                    });
                                if show_project {
                                    ui.text(format!("· {}", item.project))
                                        .text_size(11.0)
                                        .text_color(colors.tertiary)
                                        .no_shrink();
                                }
                                let (_, close_resp) = ui
                                    .row()
                                    .size(16.0, 16.0)
                                    .center()
                                    .rounded(999.0)
                                    .hover(|s| {
                                        s.bg(colors.blue.alpha(if dark { 0.30 } else { 0.20 }))
                                    })
                                    .as_button(format!("移除引用会话：{display_title}"), None)
                                    .children_with_response(|ui| {
                                        ui.icon(IconName::Close)
                                            .size(10.5)
                                            .text_color(accent_fg)
                                            .passive();
                                    });
                                if close_resp.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if close_resp.clicked() {
                                    remove_idx = Some(idx);
                                }
                            });
                    });
                }
            });
    });
    if let Some(idx) = remove_idx {
        refs.remove(idx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format_round_trips_and_restores_cleanly() {
        let item = SessionRef {
            title: "H3 加速检查".into(),
            project: "Desktop".into(),
            path: r"C:\Users\admin\.pi\agent\sessions\proj\abc.jsonl".into(),
        };
        let composed = compose_prompt("按这个结论继续", std::slice::from_ref(&item));
        assert!(composed.starts_with(WIRE_PREFIX));
        assert!(composed.ends_with("按这个结论继续"));

        let mut draft = String::new();
        let mut restored = Vec::new();
        restore_into(&mut draft, &mut restored, &composed);
        assert_eq!(draft, "按这个结论继续");
        assert_eq!(restored, vec![item]);
    }

    #[test]
    fn add_ref_deduplicates_by_path_and_caps_limit() {
        let mut refs = Vec::new();
        for i in 0..(MAX_REFS + 3) {
            add_ref(
                &mut refs,
                SessionRef {
                    title: format!("会话 {i}"),
                    project: "p".into(),
                    path: format!(r"C:\sessions\s{i}.jsonl"),
                },
            );
        }
        assert_eq!(refs.len(), MAX_REFS);
        add_ref(
            &mut refs,
            SessionRef {
                title: "重复".into(),
                project: "p".into(),
                path: r"c:/sessions/s0.jsonl".into(),
            },
        );
        assert_eq!(refs.len(), MAX_REFS);
    }
}
