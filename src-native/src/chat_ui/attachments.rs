use cpui::{CursorIcon, IconName, Ui};

use crate::{
    composer_menu,
    composer_session_refs::{self, SessionRef},
    skin,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttachmentKind {
    Inline,
    File(String),
    Session { path: String, project: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptAttachment {
    pub name: String,
    pub content: String,
    pub kind: AttachmentKind,
}

/// Extracts `[name]\n...\n[/name]`, `文件："..."`, and `引用会话：{...}` attachments from a prompt.
pub fn split_prompt_attachments(prompt: &str) -> (String, Vec<PromptAttachment>) {
    let mut attachments = Vec::new();
    let mut rest = prompt.to_owned();
    while let Some((before, name, content, after)) = extract_tagged_block(&rest) {
        attachments.push(PromptAttachment {
            name,
            content,
            kind: AttachmentKind::Inline,
        });
        rest = match (before.trim_end(), after.trim_start()) {
            ("", a) => a.to_owned(),
            (b, "") => b.to_owned(),
            (b, a) => format!("{b}\n\n{a}"),
        };
    }
    let mut kept = Vec::new();
    for part in rest.split("\n\n") {
        let trimmed = part.trim();
        if let Some(session_ref) = composer_session_refs::parse_wire_line(trimmed) {
            let title = if session_ref.title.trim().is_empty() {
                "未命名会话".to_owned()
            } else {
                session_ref.title
            };
            attachments.push(PromptAttachment {
                name: title,
                content: session_ref.path.clone(),
                kind: AttachmentKind::Session {
                    path: session_ref.path,
                    project: session_ref.project,
                },
            });
            continue;
        }
        if let Some(quoted) = trimmed.strip_prefix("文件：")
            && let Ok(path) = serde_json::from_str::<String>(quoted)
        {
            let name = path
                .rsplit(['/', '\\'])
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or(&path);
            attachments.push(PromptAttachment {
                name: name.to_owned(),
                content: path.clone(),
                kind: AttachmentKind::File(path),
            });
            continue;
        }
        if trimmed.starts_with("[Image: original ")
            && trimmed.ends_with("to map to original image.]")
        {
            continue;
        }
        if !part.is_empty() {
            kept.push(part);
        }
    }
    (kept.join("\n\n").trim().to_owned(), attachments)
}

pub fn format_prompt_attachments(text: &str, attachments: &[PromptAttachment]) -> String {
    let mut parts: Vec<String> = attachments
        .iter()
        .map(|item| match &item.kind {
            AttachmentKind::File(path) => format!(
                "文件：{}",
                serde_json::to_string(path).unwrap_or_else(|_| format!("\"{path}\""))
            ),
            AttachmentKind::Session { path, project } => {
                composer_session_refs::format_wire_line(&SessionRef {
                    title: item.name.clone(),
                    project: project.clone(),
                    path: path.clone(),
                })
            }
            AttachmentKind::Inline => format!("[{}]\n{}\n[/{}]", item.name, item.content, item.name),
        })
        .collect();
    let trimmed = text.trim();
    if !trimmed.is_empty() {
        parts.push(trimmed.to_owned());
    }
    parts.join("\n\n")
}

/// Exact React `MessageFiles`: right-aligned attachment cards above the user bubble.
pub fn render_files(ui: &mut Ui<'_>, files: &[PromptAttachment]) {
    render_files_mode(ui, files, true);
}

pub fn render_files_mode(ui: &mut Ui<'_>, files: &[PromptAttachment], interactive: bool) {
    if files.is_empty() {
        return;
    }
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let session_bg = colors.blue.alpha(if dark { 0.16 } else { 0.10 });
    let session_bg_hover = colors.blue.alpha(if dark { 0.22 } else { 0.15 });
    let session_border = colors.blue.alpha(if dark { 0.40 } else { 0.30 });
    let session_fg = colors.badge_input_text;

    ui.flow()
        .justify_end()
        .gap(layout.small)
        .children(|ui| {
            for file in files {
                match &file.kind {
                    AttachmentKind::Session { project, .. } => {
                        let subtitle = if project.trim().is_empty() {
                            "引用会话".to_owned()
                        } else {
                            format!("引用会话 · {project}")
                        };
                        ui.row()
                            .max_w(260.0)
                            .px(10.0)
                            .py(7.0)
                            .gap(layout.small)
                            .items_center()
                            .rounded(layout.card)
                            .bg(session_bg)
                            .border(1, session_border)
                            .when(interactive, |c| c.hover(|s| s.bg(session_bg_hover)))
                            .children(|ui| {
                                composer_menu::session_icon().show(ui, session_fg);
                                ui.column().gap(2.0).children(|ui| {
                                    ui.text(format!("@{}", file.name))
                                        .text_size(13.0)
                                        .font_medium()
                                        .text_color(session_fg)
                                        .truncate();
                                    ui.text(&subtitle)
                                        .text_size(11.0)
                                        .text_color(colors.tertiary)
                                        .truncate();
                                });
                            });
                    }
                    AttachmentKind::File(path) => {
                        let (_, card) = ui
                            .row()
                            .max_w(240.0)
                            .p(layout.medium)
                            .gap(layout.small)
                            .items_center()
                            .rounded(layout.card)
                            .border(1, colors.border)
                            .when(interactive, |c| c.hover(|s| s.bg(colors.hover)))
                            .children_with_response(|ui| {
                                ui.icon(IconName::FileText)
                                    .size(18)
                                    .text_color(colors.secondary)
                                    .passive();
                                ui.column().gap(2.0).children(|ui| {
                                    ui.text(&file.name)
                                        .text_size(13.0)
                                        .text_color(colors.primary)
                                        .truncate();
                                    ui.text("文件")
                                        .text_size(11.0)
                                        .text_color(colors.tertiary);
                                });
                            });
                        if interactive && card.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if interactive {
                            let abs = crate::external::expand_home(path);
                            let _ = crate::markdown_link_menu::path_context_menu(
                                ui, &card, &abs, None,
                            );
                            if card.clicked() {
                                let _ = crate::external::open_default(&abs);
                            }
                        }
                    }
                    AttachmentKind::Inline => {
                        let subtitle = format!("{} 字符", file.content.chars().count());
                        ui.row()
                            .max_w(240.0)
                            .p(layout.medium)
                            .gap(layout.small)
                            .items_center()
                            .rounded(layout.card)
                            .border(1, colors.border)
                            .when(interactive, |c| c.hover(|s| s.bg(colors.hover)))
                            .children(|ui| {
                                ui.icon(IconName::FileText)
                                    .size(18)
                                    .text_color(colors.secondary)
                                    .passive();
                                ui.column().gap(2.0).children(|ui| {
                                    ui.text(&file.name)
                                        .text_size(13.0)
                                        .text_color(colors.primary)
                                        .truncate();
                                    ui.text(&subtitle)
                                        .text_size(11.0)
                                        .text_color(colors.tertiary);
                                });
                            });
                    }
                }
            }
        });
}

fn extract_tagged_block(s: &str) -> Option<(&str, String, String, &str)> {
    let mut offset = 0usize;
    while offset < s.len() {
        let start = offset + s[offset..].find('[')?;
        let valid = start == 0 || s[..start].ends_with("\n\n");
        if valid
            && let Some(end_br) = s[start + 1..].find(']')
            && let name = &s[start + 1..start + 1 + end_br]
            && !name.is_empty()
            && !name.contains('\n')
            && s[start + 2 + end_br..].starts_with('\n')
        {
            let body_start = start + 3 + end_br;
            let close = format!("\n[/{name}]");
            if let Some(len) = s[body_start..].find(&close) {
                return Some((
                    &s[..start],
                    name.to_owned(),
                    s[body_start..body_start + len].to_owned(),
                    &s[body_start + len + close.len()..],
                ));
            }
        }
        offset = start + 1;
    }
    None
}
