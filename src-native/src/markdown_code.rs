use cpui::{CursorIcon, Ui};

use crate::{
    chat_ui::{code_block as code_card, state::UiState},
    skin,
};

pub enum InlineSpan {
    Text(String),
    Strong(String),
    Code(String),
    Link { label: String, url: String },
}

pub fn code_block(
    ui: &mut Ui<'_>,
    chat_ui: Option<&mut UiState>,
    lang: &str,
    code: &str,
    is_first: bool,
) {
    code_card::render(ui, chat_ui, lang, code, is_first);
}

pub fn render_spans(ui: &mut Ui<'_>, spans: &[InlineSpan]) {
    if spans.is_empty() {
        return;
    }
    let colors = skin::palette(ui.theme().is_dark());
    let size = ui.theme().font_size;
    if spans.iter().all(|s| matches!(s, InlineSpan::Text(_))) {
        let joined: String = spans
            .iter()
            .filter_map(|s| match s {
                InlineSpan::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect();
        for line in joined.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                ui.text(trimmed)
                    .text_size(size)
                    .text_color(colors.primary)
                    .w_fill()
                    .selectable();
            }
        }
        return;
    }
    let code_bg = colors.code.mix(colors.border_subtle.alpha(1.0), 0.08);
    ui.flow().w_fill().gap(2.0).items_center().children(|ui| {
        for span in spans {
            match span {
                InlineSpan::Text(text) => {
                    for chunk in split_flow_chunks(text) {
                        ui.text(chunk)
                            .text_size(size)
                            .text_color(colors.primary)
                            .selectable();
                    }
                }
                InlineSpan::Strong(text) => {
                    for chunk in split_flow_chunks(text) {
                        ui.text(chunk)
                            .text_size(size)
                            .font_semibold()
                            .text_color(colors.primary)
                            .selectable();
                    }
                }
                InlineSpan::Code(code) => {
                    ui.row()
                        .px(6.0)
                        .py(1.0)
                        .rounded(6.0)
                        .bg(code_bg)
                        .children(|ui| {
                            ui.text(code)
                                .mono()
                                .text_size(size - 1.2)
                                .text_color(colors.primary)
                                .selectable();
                        });
                }
                InlineSpan::Link { label, url } => {
                    let (_, link) = ui.row().children_with_response(|ui| {
                        ui.text(label).text_size(size).text_color(colors.blue_link);
                    });
                    if link.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if link.clicked() {
                        let _ = open::that_detached(url);
                    }
                }
            }
        }
    });
}

fn split_flow_chunks(text: &str) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut start = 0;
    for (idx, ch) in text.char_indices() {
        let split_after = matches!(
            ch,
            ' ' | '\n' | '，' | '。' | '；' | '：' | '、' | ',' | '.' | ';' | ':'
        );
        if split_after {
            let end = idx + ch.len_utf8();
            let part = text[start..end].trim_matches('\n');
            if !part.is_empty() {
                chunks.push(part);
            }
            start = end;
        }
    }
    if start < text.len() {
        let tail = text[start..].trim_matches('\n');
        if !tail.is_empty() {
            chunks.push(tail);
        }
    }
    chunks
}
