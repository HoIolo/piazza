use cpui::Ui;

use crate::{
    markdown_tokens::{Kind, tokenize_line},
    skin,
};

pub fn render_code(ui: &mut Ui<'_>, code: &str, wrapped: bool) {
    let dark = ui.theme().is_dark();
    let size = 12.0 + (ui.theme().font_size - 14.0) * 0.5;
    let plain = skin::palette(dark).primary;
    let lines: Vec<&str> = code.lines().collect();
    if wrapped || lines.len() > 140 {
        ui.text(code)
            .mono()
            .text_size(size)
            .text_color(plain)
            .w_fill()
            .selectable();
        return;
    }
    let syntax = skin::syntax(dark);
    ui.column().w_fill().gap(2.0).children(|ui| {
        for line in lines {
            if line.is_empty() {
                ui.text(" ").mono().text_size(size);
                continue;
            }
            let tokens = tokenize_line(line);
            ui.row().w_fill().gap(0.0).children(|ui| {
                for (text, kind) in tokens {
                    let color = match kind {
                        Kind::Plain => plain,
                        Kind::Comment => syntax.comment,
                        Kind::Keyword => syntax.keyword,
                        Kind::Literal => syntax.literal,
                        Kind::String => syntax.string,
                        Kind::Variable => syntax.variable,
                        Kind::Attribute => syntax.attribute,
                        Kind::Name => syntax.name,
                    };
                    ui.text(text)
                        .mono()
                        .text_size(size)
                        .text_color(color)
                        .selectable();
                }
            });
        }
    });
}
