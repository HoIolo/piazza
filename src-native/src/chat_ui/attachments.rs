use cpui::{CursorIcon, IconName, Ui};

use crate::skin;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptAttachment {
    pub name: String,
    pub content: String,
    pub path: Option<String>,
}

/// Exact port of React `splitPromptAttachments`: extracts `[name]\n...\n[/name]` and `文件："..."`.
pub fn split_prompt_attachments(prompt: &str) -> (String, Vec<PromptAttachment>) {
    let mut attachments = Vec::new();
    let mut rest = prompt.to_owned();
    while let Some((before, name, content, after)) = extract_tagged_block(&rest) {
        attachments.push(PromptAttachment {
            name,
            content,
            path: None,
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
                path: Some(path),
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
        .map(|item| match &item.path {
            Some(path) => format!(
                "文件：{}",
                serde_json::to_string(path).unwrap_or_else(|_| format!("\"{path}\""))
            ),
            None => format!("[{}]\n{}\n[/{}]", item.name, item.content, item.name),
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
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.row().justify_end().gap(layout.small).children(|ui| {
        for file in files {
            let subtitle = if file.path.is_some() {
                "文件".to_owned()
            } else {
                format!("{} 字符", file.content.chars().count())
            };
            let card_row = ui
                .row()
                .max_w(240.0)
                .p(layout.medium)
                .gap(layout.small)
                .items_center()
                .rounded(layout.card)
                .border(1, colors.border)
                .when(interactive, |c| c.hover(|s| s.bg(colors.hover)));
            let (_, card) = card_row.children_with_response(|ui| {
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
            if interactive && card.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if interactive
                && let Some(path) = &file.path
            {
                let abs = crate::external::expand_home(path);
                let _ = crate::markdown_link_menu::path_context_menu(ui, &card, &abs, None);
                if card.clicked() {
                    let _ = crate::external::open_default(&abs);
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
