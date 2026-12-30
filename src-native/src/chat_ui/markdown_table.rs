use cpui::{Color, Font, FontWeight, Ui};
use pulldown_cmark::{Event, Tag, TagEnd};

use crate::{
    markdown_blocks::reading_ink,
    markdown_fade::FadeWindow,
    markdown_inline::{InlineSpan, InlineStyle, render_inline_styled, spans_char_len},
    skin,
};

pub type TableCell = Vec<InlineSpan>;
pub type TableRow = Vec<TableCell>;

pub enum TableStep {
    Flush,
    Emit(TableRow, Vec<TableRow>),
    Continue,
}

#[derive(Default)]
pub struct TableAcc {
    pub in_cell: bool,
    headers: TableRow,
    rows: Vec<TableRow>,
    cur_row: TableRow,
    cell_spans: TableCell,
}

impl TableAcc {
    pub fn handle<'a>(&mut self, event: &Event<'a>) -> Option<TableStep> {
        match event {
            Event::Start(Tag::Table(_)) => {
                self.headers.clear();
                self.rows.clear();
                Some(TableStep::Flush)
            }
            Event::End(TagEnd::Table) => Some(TableStep::Emit(
                std::mem::take(&mut self.headers),
                std::mem::take(&mut self.rows),
            )),
            Event::Start(Tag::TableHead | Tag::TableRow) => {
                self.cur_row.clear();
                Some(TableStep::Continue)
            }
            Event::End(TagEnd::TableHead) => {
                self.headers = std::mem::take(&mut self.cur_row);
                Some(TableStep::Continue)
            }
            Event::End(TagEnd::TableRow) => {
                self.rows.push(std::mem::take(&mut self.cur_row));
                Some(TableStep::Continue)
            }
            Event::Start(Tag::TableCell) => {
                self.in_cell = true;
                self.cell_spans.clear();
                Some(TableStep::Continue)
            }
            Event::End(TagEnd::TableCell) => {
                self.cur_row.push(std::mem::take(&mut self.cell_spans));
                self.in_cell = false;
                Some(TableStep::Continue)
            }
            _ => None,
        }
    }

    pub fn push_text(&mut self, text: &str, style: InlineStyle) {
        if let Some(InlineSpan::Text {
            text: last,
            style: last_style,
        }) = self.cell_spans.last_mut()
            && *last_style == style
        {
            last.push_str(text);
        } else {
            self.cell_spans.push(InlineSpan::Text {
                text: text.to_owned(),
                style,
            });
        }
    }

    pub fn push_code(&mut self, code: &str) {
        self.cell_spans.push(InlineSpan::Code(code.to_owned()));
    }

    pub fn push_link(&mut self, label: String, url: String, style: InlineStyle) {
        self.cell_spans.push(InlineSpan::Link { label, url, style });
    }
}

pub fn table_char_len(headers: &[TableCell], rows: &[TableRow]) -> usize {
    let h: usize = headers.iter().map(|c| spans_char_len(c)).sum();
    let r: usize = rows
        .iter()
        .flat_map(|row| row.iter())
        .map(|c| spans_char_len(c))
        .sum();
    h + r
}

/// Open borderless editorial table: flush left edge, crisp horizontal hairlines,
/// proportional content-aware column widths, and full inline formatting inside cells.
pub fn render_table(
    ui: &mut Ui<'_>,
    headers: &[TableCell],
    rows: &[TableRow],
    max_w: f32,
    fade: Option<FadeWindow>,
    cwd: &str,
) -> Option<crate::markdown_link_menu::InlineAction> {
    let cols = headers
        .len()
        .max(rows.iter().map(Vec::len).max().unwrap_or(0));
    if cols == 0 {
        return None;
    }
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let (body_ink, heading_ink, secondary_ink) = reading_ink(dark);
    let head_size = (ui.theme().font_size - 1.0).max(12.5);
    let body_size = (ui.theme().font_size - 0.5).max(13.0);
    let avail = max_w.max(240.0);
    let min_table_w = (cols as f32) * 96.0;
    let needs_scroll = cols >= 4 && min_table_w > avail;
    let target_w = if needs_scroll { min_table_w } else { avail };
    let widths = column_widths(ui, cols, headers, rows, head_size, body_size, target_w);
    let total_w: f32 = widths.iter().sum();
    let line_a = fade.map_or(1.0, |f| f.element_opacity(0.0));

    let table_bg = if dark {
        Color::hex(0xffffff).alpha(0.022 * line_a)
    } else {
        Color::hex(0xfafbfd).alpha(line_a)
    };
    let table_border = if dark {
        Color::hex(0xffffff).alpha(0.09 * line_a)
    } else {
        Color::hex(0x0f172a).alpha(0.085 * line_a)
    };
    let head_div = if dark {
        Color::hex(0xffffff).alpha(0.11 * line_a)
    } else {
        Color::hex(0x0f172a).alpha(0.10 * line_a)
    };

    let mut clicked_link = None;
    let paint_body = |ui: &mut Ui<'_>| {
        let mut offset = 0usize;
        ui.column()
            .w_fill()
            .rounded(10.0)
            .border(1, table_border)
            .bg(table_bg)
            .children(|ui| {
                if !headers.is_empty() {
                    ui.row()
                        .w_fill()
                        .px(13.0)
                        .py(9.0)
                        .items_start()
                        .children(|ui| {
                            for (c, &w) in widths.iter().enumerate() {
                                let cell = headers.get(c).map(Vec::as_slice).unwrap_or(&[]);
                                let len = spans_char_len(cell);
                                let cf = fade.and_then(|f| {
                                    ((offset + len) as f32 > f.solid).then(|| f.shifted(offset))
                                });
                                let pr = if c + 1 == cols { 0.0 } else { 18.0 };
                                let cell_w = (w - pr - 26.0 / cols as f32).max(40.0);
                                let hit = ui
                                    .column()
                                    .w((w - 26.0 / cols as f32).max(44.0))
                                    .min_w(0.0)
                                    .pr(pr)
                                    .children(|ui| {
                                        render_inline_styled(
                                            ui,
                                            cell,
                                            head_size,
                                            heading_ink,
                                            FontWeight::SEMIBOLD,
                                            cell_w,
                                            cf,
                                            cwd,
                                        )
                                    });
                                if hit.is_some() {
                                    clicked_link = hit;
                                }
                                offset += len;
                            }
                        });
                    super::divider(ui, head_div);
                }
                for (ri, row) in rows.iter().enumerate() {
                    let is_last = ri + 1 == rows.len();
                    ui.row()
                        .w_fill()
                        .px(13.0)
                        .py(9.5)
                        .items_start()
                        .children(|ui| {
                            for (c, &w) in widths.iter().enumerate() {
                                let cell = row.get(c).map(Vec::as_slice).unwrap_or(&[]);
                                let len = spans_char_len(cell);
                                let cf = fade.and_then(|f| {
                                    ((offset + len) as f32 > f.solid).then(|| f.shifted(offset))
                                });
                                let pr = if c + 1 == cols { 0.0 } else { 18.0 };
                                let cell_w = (w - pr - 26.0 / cols as f32).max(40.0);
                                let (cell_ink, cell_wgt) = if c == 0 {
                                    (body_ink, FontWeight::MEDIUM)
                                } else {
                                    (secondary_ink, FontWeight::NORMAL)
                                };
                                let hit = ui
                                    .column()
                                    .w((w - 26.0 / cols as f32).max(44.0))
                                    .min_w(0.0)
                                    .pr(pr)
                                    .children(|ui| {
                                        render_inline_styled(
                                            ui,
                                            cell,
                                            body_size,
                                            cell_ink,
                                            cell_wgt,
                                            cell_w,
                                            cf,
                                            cwd,
                                        )
                                    });
                                if hit.is_some() {
                                    clicked_link = hit;
                                }
                                offset += len;
                            }
                        });
                    if !is_last {
                        super::divider(
                            ui,
                            colors.border_subtle.alpha(colors.border_subtle.a * line_a),
                        );
                    }
                }
            });
    };

    if needs_scroll {
        ui.scroll().flex_row().w_fill().children(|ui| {
            ui.column().w(total_w).children(paint_body);
        });
    } else {
        ui.column().w_fill().children(paint_body);
    }
    clicked_link
}

fn column_widths(
    ui: &Ui<'_>,
    cols: usize,
    headers: &[TableCell],
    rows: &[TableRow],
    head_size: f32,
    body_size: f32,
    avail: f32,
) -> Vec<f32> {
    let head_font = Font::ui(head_size).weight(FontWeight::MEDIUM);
    let body_font = Font::ui(body_size);
    let mut desired = vec![64.0f32; cols];
    for c in 0..cols {
        let pad = if c + 1 == cols { 8.0 } else { 26.0 };
        if let Some(cell) = headers.get(c) {
            let text: String = cell.iter().map(InlineSpan::plain).collect();
            desired[c] = desired[c].max(ui.text_width(head_font, &text) + pad);
        }
        for row in rows {
            if let Some(cell) = row.get(c) {
                let text: String = cell.iter().map(InlineSpan::plain).collect();
                let extra = cell
                    .iter()
                    .filter(|s| matches!(s, InlineSpan::Code(_)))
                    .count() as f32
                    * 12.0;
                desired[c] = desired[c].max(ui.text_width(body_font, &text) + pad + extra);
            }
        }
        desired[c] = desired[c].clamp(64.0, 480.0);
    }
    let sum: f32 = desired.iter().sum();
    if sum <= 0.0 {
        return vec![avail / cols as f32; cols];
    }
    let min_col = (avail / cols as f32).min(72.0);
    if sum <= avail {
        let slack = avail - sum;
        let max_d = desired.iter().copied().fold(1.0f32, f32::max);
        let weights: Vec<f32> = desired.iter().map(|&d| (d / max_d).powf(1.4)).collect();
        let wsum: f32 = weights.iter().sum();
        desired
            .iter()
            .zip(weights)
            .map(|(&d, w)| (d + slack * (w / wsum)).floor())
            .collect()
    } else {
        let mut out: Vec<f32> = desired
            .iter()
            .map(|&d| (d * (avail / sum)).max(min_col))
            .collect();
        let total: f32 = out.iter().sum();
        if total > avail {
            let scale = avail / total;
            for w in &mut out {
                *w = (*w * scale).floor();
            }
        }
        out
    }
}
