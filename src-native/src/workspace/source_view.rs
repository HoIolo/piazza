use crate::{
    markdown_tokens::{Kind, tokenize_line},
    skin,
    skin_tokens::px,
};
use cpui::{Font, Ui};

#[derive(Default)]
struct Markup {
    tag: bool,
    comment: bool,
}

impl Markup {
    fn line<'a>(&mut self, mut rest: &'a str) -> Vec<(&'a str, Kind)> {
        let mut out = Vec::new();
        while !rest.is_empty() {
            if self.comment || (!self.tag && rest.starts_with("<!--")) {
                let end = rest.find("-->").map(|i| i + 3);
                self.comment = end.is_none();
                let n = end.unwrap_or(rest.len());
                out.push((&rest[..n], Kind::Comment));
                rest = &rest[n..];
            } else if !self.tag
                && rest.starts_with('<')
                && rest
                    .as_bytes()
                    .get(1)
                    .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, b'/' | b'!' | b'?'))
            {
                let n = rest
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .unwrap_or(rest.len());
                out.push((&rest[..n], Kind::Keyword));
                rest = &rest[n..];
                self.tag = true;
            } else if self.tag {
                let first = rest.chars().next().unwrap();
                let (n, kind) = match first {
                    '"' | '\'' => (
                        rest[1..].find(first).map_or(rest.len(), |i| i + 2),
                        Kind::String,
                    ),
                    '>' => {
                        self.tag = false;
                        (1, Kind::Keyword)
                    }
                    '=' | '/' => (1, Kind::Plain),
                    c if c.is_whitespace() => (
                        rest.find(|ch: char| !ch.is_whitespace())
                            .unwrap_or(rest.len()),
                        Kind::Plain,
                    ),
                    _ => (
                        rest.find(|c: char| c.is_whitespace() || "=/>".contains(c))
                            .unwrap_or(rest.len()),
                        Kind::Attribute,
                    ),
                };
                out.push((&rest[..n], kind));
                rest = &rest[n..];
            } else {
                let start = rest.chars().next().unwrap().len_utf8();
                let n = rest[start..].find('<').map_or(rest.len(), |i| start + i);
                out.extend(tokenize_line(&rest[..n]));
                rest = &rest[n..];
            }
        }
        out
    }
}

pub(super) fn render(ui: &mut Ui<'_>, text: &str, html: bool, wrap: bool) {
    let dark = ui.theme().is_dark();
    let palette = skin::palette(dark);
    let syntax = skin::syntax(dark);
    let pad = skin::layout().small;
    let size = px("fs-code");
    let line_h = (size * 1.6).round();
    let font = Font::mono(size);
    let mut markup = Markup::default();
    let mut width = 0f32;
    let rows: Vec<_> = text
        .lines()
        .map(|line| {
            let tokens = if html {
                markup.line(line)
            } else {
                tokenize_line(line)
            };
            if !wrap {
                width = width.max(tokens.iter().map(|(s, _)| ui.text_width(font, s)).sum());
            }
            tokens
        })
        .collect();
    let body = |ui: &mut Ui<'_>| {
        ui.scroll()
            .fill()
            .when(!wrap, |s| s.min_w(width + pad * 3.))
            .p(pad)
            .gap(0.)
            .children(|ui| {
                for tokens in rows {
                    ui.row()
                        .w_fill()
                        .min_h(line_h)
                        .gap(0.)
                        .when(wrap, |r| r.flex_wrap().gap_y(px("sp-1")))
                        .children(|ui| {
                            for (mut text, kind) in tokens {
                                let color = match kind {
                                    Kind::Plain => palette.primary,
                                    Kind::Comment => syntax.comment,
                                    Kind::Keyword => syntax.keyword,
                                    Kind::Literal => syntax.literal,
                                    Kind::String => syntax.string,
                                    Kind::Variable => syntax.variable,
                                    Kind::Attribute => syntax.attribute,
                                    Kind::Name => syntax.name,
                                };
                                while !text.is_empty() {
                                    let n = if wrap {
                                        text.char_indices().nth(16).map_or(text.len(), |(i, _)| i)
                                    } else {
                                        text.len()
                                    };
                                    ui.text(&text[..n])
                                        .preformatted()
                                        .mono()
                                        .line_height(1.6)
                                        .text_size(size)
                                        .text_color(color)
                                        .no_shrink()
                                        .selectable();
                                    text = &text[n..];
                                }
                            }
                        });
                }
            });
    };
    ui.column()
        .fill()
        .rounded(skin::layout().item_radius)
        .bg(palette.code)
        .overflow_hidden()
        .children(|ui| {
            if wrap {
                body(ui)
            } else {
                ui.scroll().flex_row().fill().children(body);
            }
        });
}

#[cfg(test)]
#[test]
fn html_tags_attributes_strings_and_comments_keep_original_text() {
    let mut parser = Markup::default();
    for line in [
        "<!doctype html>",
        "<svg aria-label=\"中文 > test\">",
        "<!-- x",
        " y -->",
        "<script>let i = 4 < 5;</script>",
    ] {
        let runs = parser.line(line);
        assert_eq!(runs.iter().map(|(s, _)| *s).collect::<String>(), line);
        if line.starts_with("<svg") {
            assert!(matches!(runs[0].1, Kind::Keyword));
            assert!(
                runs.iter()
                    .any(|(t, k)| *t == "aria-label" && matches!(k, Kind::Attribute))
            );
            assert!(runs.iter().any(|(_, k)| matches!(k, Kind::String)));
        }
    }
}
