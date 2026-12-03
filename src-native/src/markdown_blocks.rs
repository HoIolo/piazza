use cpui::{Rect, Sizing, Ui};
use pulldown_cmark::HeadingLevel;

use crate::{
    chat_ui::markdown_table::TableAcc,
    markdown_code::{InlineSpan, render_spans},
    skin,
};

#[derive(Default)]
pub struct ParseState {
    pub spans: Vec<InlineSpan>,
    pub strong: bool,
    pub link_url: Option<String>,
    pub link_label: String,
    pub code_lang: Option<String>,
    pub code_buf: String,
    pub heading: Option<HeadingLevel>,
    pub quote_depth: usize,
    pub lists: Vec<Option<u64>>,
    pub item_prefix: Option<String>,
    pub table: TableAcc,
    pub block_index: usize,
}

impl ParseState {
    pub fn push_text(&mut self, value: &str) {
        if self.table.in_cell {
            self.table.push(value);
        } else if self.code_lang.is_some() {
            self.code_buf.push_str(value);
        } else if self.link_url.is_some() {
            self.link_label.push_str(value);
        } else if self.strong {
            self.spans.push(InlineSpan::Strong(value.to_owned()));
        } else if let Some(InlineSpan::Text(last)) = self.spans.last_mut() {
            last.push_str(value);
        } else {
            self.spans.push(InlineSpan::Text(value.to_owned()));
        }
    }

    pub fn flush(&mut self, ui: &mut Ui<'_>) {
        if self.spans.is_empty() {
            return;
        }
        let first = self.block_index == 0;
        self.block_index += 1;
        flush(
            ui,
            std::mem::take(&mut self.spans),
            self.heading.take(),
            self.item_prefix.take(),
            self.lists.len(),
            self.quote_depth,
            first,
        );
    }
}

/// Exact React `Markdown.module.css` block typography:
/// - H1/H2/H3/H4 = 21 / 17.5 / 15.75 / 14px semibold
/// - Blockquote = rounded 3.5px vertical left bar (`--border-strong`), NO box border
/// - Lists = `1.625em` indent with semibold marker
pub fn flush(
    ui: &mut Ui<'_>,
    spans: Vec<InlineSpan>,
    heading: Option<HeadingLevel>,
    item_prefix: Option<String>,
    list_depth: usize,
    quote_depth: usize,
    is_first: bool,
) {
    if spans.is_empty() {
        return;
    }
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    if let Some(level) = heading {
        let (size, pb) = match level {
            HeadingLevel::H1 => (21.0, 7.0),
            HeadingLevel::H2 => (17.5, 3.5),
            HeadingLevel::H3 => (15.75, 3.5),
            _ => (14.0, 0.0),
        };
        let pt = if is_first { 0.0 } else { 14.0 };
        let title: String = spans.iter().map(plain_span).collect();
        ui.row().w_fill().pt(pt).pb(pb).children(|ui| {
            ui.text(title)
                .text_size(size)
                .font_semibold()
                .text_color(colors.primary)
                .w_fill()
                .selectable();
        });
    } else if let Some(prefix) = item_prefix {
        let indent = list_depth.saturating_sub(1) as f32 * 22.0;
        ui.row()
            .w_fill()
            .pl(indent + layout.small)
            .gap(6.0)
            .items_start()
            .children(|ui| {
                ui.text(prefix)
                    .text_size(14.0)
                    .font_semibold()
                    .text_color(colors.primary);
                ui.column().fill().children(|ui| render_spans(ui, &spans));
            });
    } else if quote_depth > 0 {
        let bar = colors.border_strong;
        ui.row().w_fill().py(7.0).gap(17.5).children(|ui| {
            ui.canvas(3.5, Sizing::FILL).passive().paint(move |p| {
                let (_, h) = p.size();
                p.rounded(Rect::new(0.0, 0.0, 3.5, h), 1.75, bar);
            });
            ui.column().fill().children(|ui| render_spans(ui, &spans));
        });
    } else {
        let pt = if is_first { 0.0 } else { 4.0 };
        ui.column()
            .w_fill()
            .pt(pt)
            .children(|ui| render_spans(ui, &spans));
    }
}

fn plain_span(span: &InlineSpan) -> &str {
    match span {
        InlineSpan::Text(t) | InlineSpan::Strong(t) | InlineSpan::Code(t) => t,
        InlineSpan::Link { label, .. } => label,
    }
}
