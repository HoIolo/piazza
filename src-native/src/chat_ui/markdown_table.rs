use cpui::Ui;
use pulldown_cmark::{Event, Tag, TagEnd};

use crate::skin;

#[derive(Default)]
pub struct TableAcc {
    pub in_cell: bool,
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    cur_row: Vec<String>,
    cell_buf: String,
}

impl TableAcc {
    pub fn handle<'a>(&mut self, ui: &mut Ui<'_>, event: &Event<'a>) -> Option<bool> {
        match event {
            Event::Start(Tag::Table(_)) => {
                (self.headers.clear(), self.rows.clear());
                Some(true)
            }
            Event::End(TagEnd::Table) => {
                render_table(ui, &self.headers, &self.rows);
                Some(false)
            }
            Event::Start(Tag::TableHead | Tag::TableRow) => {
                self.cur_row.clear();
                Some(false)
            }
            Event::End(TagEnd::TableHead) => {
                self.headers = std::mem::take(&mut self.cur_row);
                Some(false)
            }
            Event::End(TagEnd::TableRow) => {
                self.rows.push(std::mem::take(&mut self.cur_row));
                Some(false)
            }
            Event::Start(Tag::TableCell) => {
                (self.in_cell = true, self.cell_buf.clear());
                Some(false)
            }
            Event::End(TagEnd::TableCell) => {
                self.cur_row.push(std::mem::take(&mut self.cell_buf));
                self.in_cell = false;
                Some(false)
            }
            _ => None,
        }
    }

    pub fn push(&mut self, text: &str) {
        self.cell_buf.push_str(text);
    }
}

/// Exact React `Markdown.module.css` `.table`: horizontal rules only, zero left padding.
pub fn render_table(ui: &mut Ui<'_>, headers: &[String], rows: &[Vec<String>]) {
    let cols = headers
        .len()
        .max(rows.iter().map(Vec::len).max().unwrap_or(0));
    if cols == 0 {
        return;
    }
    let colors = skin::palette(ui.theme().is_dark());
    ui.column().w_fill().py(14.0).children(|ui| {
        if !headers.is_empty() {
            ui.row().w_fill().py(7.0).gap(21.0).children(|ui| {
                for c in 0..cols {
                    let cell = headers.get(c).map(String::as_str).unwrap_or("");
                    ui.text(cell)
                        .text_size(12.25)
                        .font_semibold()
                        .text_color(colors.primary)
                        .w_fill()
                        .selectable();
                }
            });
            super::divider(ui, colors.border_strong);
        }
        for (ri, row) in rows.iter().enumerate() {
            let is_last = ri + 1 == rows.len();
            ui.row()
                .w_fill()
                .pt(8.75)
                .pb(if is_last { 21.0 } else { 8.75 })
                .gap(21.0)
                .children(|ui| {
                    for c in 0..cols {
                        let cell = row.get(c).map(String::as_str).unwrap_or("");
                        ui.text(cell)
                            .text_size(12.25)
                            .text_color(colors.primary)
                            .w_fill()
                            .selectable();
                    }
                });
            if !is_last {
                super::divider(ui, colors.border_subtle);
            }
        }
    });
}
