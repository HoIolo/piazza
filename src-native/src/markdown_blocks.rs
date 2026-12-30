use cpui::{Color, Rect, Sizing, Stroke, Ui};
use pulldown_cmark::HeadingLevel;

use crate::{
    chat_ui::{
        markdown_table::{TableAcc, TableRow, render_table, table_char_len},
        state::UiState,
    },
    markdown_code::{
        FadeWindow, InlineSpan, InlineStyle, code_block, render_inline,
        render_inline_styled, spans_char_len,
    },
    markdown_syntax::code_char_len,
    skin,
};

pub enum ListMarker {
    Bullet,
    Ordered(u64),
    Task(bool),
}

pub enum MdBlock {
    Heading {
        level: HeadingLevel,
        spans: Vec<InlineSpan>,
    },
    ListItem {
        marker: ListMarker,
        depth: usize,
        spans: Vec<InlineSpan>,
    },
    BlockQuote {
        spans: Vec<InlineSpan>,
    },
    Paragraph {
        spans: Vec<InlineSpan>,
    },
    Code {
        lang: String,
        code: String,
    },
    Table {
        headers: TableRow,
        rows: Vec<TableRow>,
    },
    Image {
        alt: String,
        src: String,
    },
    Rule,
}

impl MdBlock {
    pub fn char_len(&self) -> usize {
        match self {
            Self::Heading { spans, .. }
            | Self::ListItem { spans, .. }
            | Self::BlockQuote { spans }
            | Self::Paragraph { spans } => spans_char_len(spans),
            Self::Code { code, .. } => code_char_len(code),
            Self::Table { headers, rows } => table_char_len(headers, rows),
            Self::Image { .. } | Self::Rule => 0,
        }
    }
}

pub fn block_gap(prev: Option<&MdBlock>, curr: &MdBlock) -> f32 {
    let Some(prev) = prev else {
        return 0.0;
    };
    match (prev, curr) {
        (_, MdBlock::Heading { level, .. }) => match level {
            HeadingLevel::H1 => 26.0,
            HeadingLevel::H2 => 22.0,
            HeadingLevel::H3 => 17.0,
            _ => 14.0,
        },
        (MdBlock::Heading { level: HeadingLevel::H1, .. }, _) => 10.0,
        (MdBlock::Heading { .. }, MdBlock::Paragraph { .. } | MdBlock::ListItem { .. }) => 8.0,
        (MdBlock::Heading { .. }, _) => 12.0,
        (MdBlock::ListItem { .. }, MdBlock::ListItem { depth, .. }) => {
            if *depth > 1 { 4.0 } else { 6.0 }
        }
        (MdBlock::Paragraph { .. }, MdBlock::ListItem { .. }) => 7.0,
        (MdBlock::Paragraph { .. }, MdBlock::Paragraph { .. }) => 14.0,
        (MdBlock::BlockQuote { .. }, MdBlock::BlockQuote { .. }) => 6.0,
        (MdBlock::Rule, _) | (_, MdBlock::Rule) => 20.0,
        _ => 16.0,
    }
}

#[derive(Default)]
pub struct ParseState {
    pub blocks: Vec<MdBlock>,
    pub spans: Vec<InlineSpan>,
    pub style: InlineStyle,
    pub link_url: Option<String>,
    pub link_label: String,
    pub image_src: Option<String>,
    pub image_alt: String,
    pub code_lang: Option<String>,
    pub code_buf: String,
    pub heading: Option<HeadingLevel>,
    pub quote_depth: usize,
    pub lists: Vec<Option<u64>>,
    pub item_marker: Option<ListMarker>,
    pub table: TableAcc,
}

impl ParseState {
    pub fn push_text(&mut self, value: &str) {
        if self.code_lang.is_some() {
            self.code_buf.push_str(value);
        } else if self.image_src.is_some() {
            self.image_alt.push_str(value);
        } else if self.link_url.is_some() {
            self.link_label.push_str(value);
        } else if self.table.in_cell {
            self.table.push_text(value, self.style);
        } else if let Some(InlineSpan::Text { text, style }) = self.spans.last_mut()
            && *style == self.style
        {
            text.push_str(value);
        } else {
            self.spans.push(InlineSpan::Text {
                text: value.to_owned(),
                style: self.style,
            });
        }
    }

    pub fn push_code(&mut self, code: &str) {
        if self.image_src.is_some() {
            self.image_alt.push_str(code);
        } else if self.link_url.is_some() {
            self.link_label.push_str(code);
        } else if self.table.in_cell {
            self.table.push_code(code);
        } else {
            self.spans.push(InlineSpan::Code(code.to_owned()));
        }
    }

    pub fn push_link(&mut self, label: String, url: String) {
        if self.table.in_cell {
            self.table.push_link(label, url, self.style);
        } else {
            self.spans.push(InlineSpan::Link {
                label,
                url,
                style: self.style,
            });
        }
    }

    pub fn flush(&mut self) {
        if self.spans.is_empty() {
            return;
        }
        let spans = std::mem::take(&mut self.spans);
        let block = if let Some(level) = self.heading.take() {
            MdBlock::Heading { level, spans }
        } else if let Some(marker) = self.item_marker.take() {
            MdBlock::ListItem {
                marker,
                depth: self.lists.len(),
                spans,
            }
        } else if self.quote_depth > 0 {
            MdBlock::BlockQuote { spans }
        } else {
            MdBlock::Paragraph { spans }
        };
        self.blocks.push(block);
    }
}

pub fn reading_ink(dark: bool) -> (Color, Color, Color) {
    let colors = skin::palette(dark);
    let heading = if dark {
        colors.primary.mix(Color::hex(0xffffff), 0.48)
    } else {
        colors.primary.mix(Color::hex(0x11151d), 0.42)
    };
    (colors.primary, heading, colors.secondary)
}

pub fn render_block(
    ui: &mut Ui<'_>,
    chat_ui: Option<&mut UiState>,
    block: &MdBlock,
    max_w: f32,
    fade: Option<FadeWindow>,
    reads: &[&crate::chat_ui::types::ToolExec],
) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let (body_ink, heading_ink, secondary_ink) = reading_ink(dark);
    let body_size = ui.theme().font_size;
    let cwd = chat_ui
        .as_deref()
        .map(|s| s.cwd.clone())
        .unwrap_or_default();
    let mut inline_action = None;
    match block {
        MdBlock::Heading { level, spans } => {
            let (size, color, weight) = match level {
                HeadingLevel::H1 => (body_size + 5.0, heading_ink, cpui::FontWeight::SEMIBOLD),
                HeadingLevel::H2 => (body_size + 3.0, heading_ink, cpui::FontWeight::SEMIBOLD),
                HeadingLevel::H3 => (body_size + 1.5, heading_ink, cpui::FontWeight::SEMIBOLD),
                _ => (body_size, body_ink, cpui::FontWeight::SEMIBOLD),
            };
            inline_action = ui.column().w_fill().min_w(0.0).children(|ui| {
                render_inline_styled(ui, spans, size, color, weight, max_w, fade, &cwd)
            });
        }
        MdBlock::ListItem {
            marker,
            depth,
            spans,
        } => {
            inline_action = render_list_item(
                ui, marker, *depth, spans, body_size, body_ink, max_w, fade, &cwd,
            );
        }
        MdBlock::BlockQuote { spans } => {
            let bar_a = fade.map_or(1.0, |f| f.element_opacity(0.0));
            let bar = if dark {
                Color::hex(0x9da2ff).alpha(0.55 * bar_a)
            } else {
                Color::hex(0x5c60cc).alpha(0.45 * bar_a)
            };
            let bg = if dark {
                Color::hex(0xffffff).alpha(0.036 * bar_a)
            } else {
                Color::hex(0x0f172a).alpha(0.028 * bar_a)
            };
            let inner_w = (max_w - 42.0).max(80.0);
            inline_action = ui
                .row()
                .w_fill()
                .min_w(0.0)
                .px(13.0)
                .py(9.0)
                .gap(13.0)
                .rounded(9.0)
                .bg(bg)
                .children(|ui| {
                    ui.canvas(3.0, Sizing::FILL).passive().paint(move |p| {
                        let (_, h) = p.size();
                        p.rounded(Rect::new(0.0, 1.0, 3.0, (h - 2.0).max(2.0)), 1.5, bar);
                    });
                    ui.column().fill().min_w(0.0).children(|ui| {
                        render_inline(ui, spans, body_size, secondary_ink, inner_w, fade, &cwd)
                    })
                });
        }
        MdBlock::Paragraph { spans } => {
            inline_action = ui.column().w_fill().min_w(0.0).children(|ui| {
                render_inline(ui, spans, body_size, body_ink, max_w, fade, &cwd)
            });
        }
        MdBlock::Code { lang, code } => {
            code_block(ui, chat_ui, lang, code, fade);
            return;
        }
        MdBlock::Table { headers, rows } => {
            inline_action = render_table(ui, headers, rows, max_w, fade, &cwd);
        }
        MdBlock::Image { alt, src } => {
            crate::markdown_media::render_image(ui, chat_ui, alt, src, max_w, fade, reads);
            return;
        }
        MdBlock::Rule => {
            let c = colors.border;
            ui.row()
                .w_fill()
                .children(|ui| crate::chat_ui::divider(ui, c));
        }
    }
    match inline_action {
        Some(crate::markdown_link_menu::InlineAction::OpenLink(dest)) => {
            crate::markdown_media::open_link(chat_ui, &dest);
        }
        Some(crate::markdown_link_menu::InlineAction::OpenWorkspaceFile(rel)) => {
            if let Some(state) = chat_ui {
                state.pending_open_file = Some(rel);
            }
        }
        None => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn render_list_item(
    ui: &mut Ui<'_>,
    marker: &ListMarker,
    depth: usize,
    spans: &[InlineSpan],
    size: f32,
    body_ink: Color,
    max_w: f32,
    fade: Option<FadeWindow>,
    cwd: &str,
) -> Option<crate::markdown_link_menu::InlineAction> {
    let colors = skin::palette(ui.theme().is_dark());
    let indent = 4.0 + depth.saturating_sub(1) as f32 * 20.0;
    let marker_w = match marker {
        ListMarker::Bullet => 12.0,
        ListMarker::Ordered(n) => {
            let digits = if *n >= 100 { 30.0 } else if *n >= 10 { 24.0 } else { 18.0 };
            digits
        }
        ListMarker::Task(_) => 16.0,
    };
    let gap = 6.0;
    let inner_w = (max_w - indent - marker_w - gap).max(80.0);
    let marker_a = fade.map_or(1.0, |f| f.element_opacity(0.0));
    let raw_line = ui.line_height(size);
    let cy = (raw_line * 0.54).round();
    let text_color = match marker {
        ListMarker::Task(true) => colors.secondary,
        _ => body_ink,
    };
    ui.row()
        .w_fill()
        .min_w(0.0)
        .pl(indent)
        .gap(gap)
        .items_start()
        .children(|ui| {
            match marker {
                ListMarker::Bullet => {
                    let dot_color = colors.tertiary.alpha(colors.tertiary.a * marker_a);
                    ui.canvas(marker_w, raw_line).passive().paint(move |p| {
                        if depth <= 1 {
                            p.rounded(Rect::new(4.1, cy - 1.9, 3.8, 3.8), 1.9, dot_color);
                        } else if depth == 2 {
                            p.circle((6.0, cy), 2.1, 1.15, dot_color);
                        } else {
                            p.rounded(Rect::new(4.4, cy - 1.6, 3.2, 3.2), 0.8, dot_color);
                        }
                    });
                }
                ListMarker::Ordered(n) => {
                    let num_color = colors.secondary.alpha(colors.secondary.a * marker_a);
                    ui.row()
                        .min_w(marker_w)
                        .min_h(raw_line)
                        .items_start()
                        .children(|ui| {
                            ui.text(format!("{n}."))
                                .text_size(size)
                                .text_color(num_color)
                                .no_shrink();
                        });
                }
                ListMarker::Task(done) => {
                    let done = *done;
                    let fill = colors.blue.alpha(colors.blue.a * marker_a);
                    let border = colors.border_strong.alpha(colors.border_strong.a * marker_a);
                    let check = Color::hex(0xffffff).alpha(marker_a);
                    let top = (cy - 7.0).max(1.0);
                    if done {
                        ui.canvas(marker_w, raw_line).passive().paint(move |p| {
                            p.rounded(Rect::new(1.0, top, 14.0, 14.0), 4.0, fill);
                            let mark = [
                                Stroke::Line(4.3, top + 7.2, 6.6, top + 9.5),
                                Stroke::Line(6.6, top + 9.5, 11.3, top + 4.8),
                            ];
                            p.strokes(&mark, 1.45, check);
                        });
                    } else {
                        ui.column()
                            .w(marker_w)
                            .h(raw_line)
                            .pt(top)
                            .pl(1.0)
                            .children(|ui| {
                                ui.row()
                                    .size(14.0, 14.0)
                                    .rounded(4.0)
                                    .border(1.2, border);
                            });
                    }
                }
            }
            ui.column()
                .fill()
                .min_w(0.0)
                .children(|ui| render_inline(ui, spans, size, text_color, inner_w, fade, cwd))
        })
}
