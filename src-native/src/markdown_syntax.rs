use cpui::Ui;

use crate::{
    markdown_fade::FadeWindow,
    markdown_tokens::{Kind, tokenize_line},
    skin,
};

pub fn code_char_len(code: &str) -> usize {
    code.trim_end_matches('\n').chars().count()
}

pub fn render_code(ui: &mut Ui<'_>, code: &str, wrapped: bool, fade: Option<FadeWindow>) {
    let dark = ui.theme().is_dark();
    let size = (ui.theme().font_size - 1.0).max(12.0);
    let plain = skin::palette(dark).primary;
    let lines: Vec<&str> = code.lines().collect();
    if wrapped || lines.len() > 160 {
        let el = ui
            .text(code)
            .mono()
            .text_size(size)
            .line_height(1.58)
            .text_color(plain)
            .w_fill()
            .selectable();
        if let Some(tf) = fade.and_then(|f| f.slice(0, code.chars().count())) {
            el.text_fade(tf);
        }
        return;
    }
    let syntax = skin::syntax(dark);
    let comment_color = if dark {
        syntax.comment.alpha(syntax.comment.a * 0.62)
    } else {
        syntax.comment.alpha(syntax.comment.a * 0.72)
    };
    let line_h = (size * 1.58).round();
    ui.column().gap(0.0).children(|ui| {
        let mut offset = 0usize;
        for (line_idx, line) in lines.iter().enumerate() {
            if line_idx > 0 {
                offset += 1;
            }
            if line.is_empty() {
                ui.row().min_h(line_h).children(|ui| {
                    ui.text(" ").mono().text_size(size).no_shrink();
                });
                continue;
            }
            let tokens = tokenize_line(line);
            ui.row().min_h(line_h).gap(0.0).items_center().children(|ui| {
                for (text, kind) in tokens {
                    let len = text.chars().count();
                    let color = match kind {
                        Kind::Plain => plain,
                        Kind::Comment => comment_color,
                        Kind::Keyword => syntax.keyword,
                        Kind::Literal => syntax.literal,
                        Kind::String => syntax.string,
                        Kind::Variable => syntax.variable,
                        Kind::Attribute => syntax.attribute,
                        Kind::Name => syntax.name,
                    };
                    let el = ui
                        .text(text)
                        .mono()
                        .text_size(size)
                        .text_color(color)
                        .no_shrink()
                        .selectable();
                    if let Some(tf) = fade.and_then(|f| f.slice(offset, len)) {
                        el.text_fade(tf);
                    }
                    offset += len;
                }
            });
        }
    });
}
