//! Label text: line wrapping, selection, copying and position mapping.

mod multi;
#[cfg(test)]
mod tests;

use cpui_render::{Font, Renderer};

use super::Context;
use super::touch::{EditCommand, End, move_end};
use crate::edit::Cursor;
use crate::element::Content;
use crate::id::Id;
use crate::input::{Key, KeySet};
use crate::CursorIcon;

use multi::node_selection_range;

/// One endpoint of a label text selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TextPoint {
    pub(crate) id: Id,
    pub(crate) offset: usize,
}

/// Label text selection spanning one or more selectable text widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TextSelection {
    pub(crate) anchor: TextPoint,
    pub(crate) caret: TextPoint,
}

impl TextSelection {
    pub(crate) fn collapsed(id: Id, offset: usize) -> Self {
        let p = TextPoint { id, offset };
        Self {
            anchor: p,
            caret: p,
        }
    }

    #[cfg(test)]
    pub(crate) fn single_range(self) -> std::ops::Range<usize> {
        if self.anchor.id == self.caret.id {
            self.anchor.offset.min(self.caret.offset)..self.anchor.offset.max(self.caret.offset)
        } else {
            0..0
        }
    }
}

pub(super) fn clamp_byte_offset(text: &str, mut pos: usize) -> usize {
    pos = pos.min(text.len());
    while !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

fn ordered_endpoints(a: (usize, usize), b: (usize, usize)) -> ((usize, usize), (usize, usize)) {
    if a.0 < b.0 || (a.0 == b.0 && a.1 <= b.1) {
        (a, b)
    } else {
        (b, a)
    }
}

fn find_selectable(list: &[(Id, u32)], id: Id) -> Option<(usize, u32)> {
    list.iter()
        .enumerate()
        .find(|&(_, &(i, _))| i == id)
        .map(|(idx, &(_, n))| (idx, n))
}

impl Context {
    /// Wraps text to its laid-out width, or ellipsizes unwrapped overflow, and writes back heights.
    pub(super) fn wrap_texts(&mut self, renderer: &Renderer) {
        self.lines.clear();
        for i in 0..self.elements.len() {
            let Content::Text {
                text,
                font,
                line_height,
                wrap,
                preformatted,
                ..
            } = &self.elements[i]
            else {
                continue;
            };
            let (range, face, line_height, wrap, preformatted) = (
                text.clone(),
                *font,
                *line_height,
                *wrap,
                *preformatted,
            );
            let node = &self.tree.nodes[i];
            let width = node.rect.w - node.style.padding.left - node.style.padding.right;
            let s = &self.strings[range.start as usize..range.end as usize];
            let width_of = |t: &str| renderer.font_system().measure(face, t);
            if !wrap && !preformatted {
                if node.content.0 <= width + 0.5 {
                    continue;
                }
                let cut = crate::wrap::truncate(
                    s,
                    width + 0.5 - width_of(crate::wrap::ELLIPSIS),
                    width_of,
                );
                let start = self.lines.len() as u32;
                self.lines.push((range.start, range.start + cut as u32));
                if let Content::Text {
                    lines, ellipsis, ..
                } = &mut self.elements[i]
                {
                    (*lines, *ellipsis) = (start..start + 1, true);
                }
                continue;
            }
            let start = self.lines.len() as u32;
            let lines = &mut self.lines;
            let count = if preformatted {
                let mut at = range.start;
                for line in s.split('\n') {
                    lines.push((at, at + line.trim_end_matches('\r').len() as u32));
                    at += line.len() as u32 + 1;
                }
                lines.len() - start as usize
            } else {
                crate::wrap::break_lines(s, width + 0.5, width_of, |r| {
                    lines.push((range.start + r.start as u32, range.start + r.end as u32))
                })
            };
            let m = renderer.font_system().metrics(face);
            let line = (m.ascent + m.descent).ceil();
            self.tree.nodes[i].content.1 = line
                + crate::wrap::line_advance_scaled(line, face.size, line_height)
                    * (count - 1) as f32;
            if let Content::Text { lines, .. } = &mut self.elements[i] {
                *lines = start..self.lines.len() as u32;
            }
        }
    }

    /// Updates label selection across one or more selectable nodes and handles copy.
    pub(super) fn select_text(&mut self, renderer: &Renderer) {
        let hit = self
            .hot
            .and_then(|id| Some((id, find_selectable(&self.selectables, id)?.1)))
            .zip(self.input.pointer);
        // Keep the selection when pressing a handle or the edit menu.
        let on_touch_ui = self.hot.is_some_and(|id| self.touch.contains(id));
        if self.input.pressed && !on_touch_ui {
            self.handle_text_press(renderer, hit);
        }
        // Long press selects the word.
        if let Some(((id, node), at)) =
            hit.filter(|((id, _), _)| self.touch.long_press == Some(*id))
        {
            let pos = self.text_offset(renderer, node, at);
            let word = crate::edit::word_at(self.text_of_node(node), pos);
            let sel = TextSelection {
                anchor: TextPoint {
                    id,
                    offset: word.start,
                },
                caret: TextPoint {
                    id,
                    offset: word.end,
                },
            };
            self.text_selection = Some(sel);
            self.text_dragging = false;
            self.touch.owner = Some(id);
        }
        if !self.input.down || self.input.released || self.input.cancel {
            self.text_dragging = false;
        }
        let Some(mut sel) = self.text_selection else {
            return;
        };
        let Some((anchor_idx, anchor_node)) = find_selectable(&self.selectables, sel.anchor.id)
        else {
            self.text_selection = None;
            self.text_dragging = false;
            return;
        };
        let scope = self.selection_scope(anchor_node);
        if find_selectable(&self.selectables, sel.caret.id).is_none() {
            sel.caret = sel.anchor;
        }
        if self.text_dragging
            && self.dragged()
            && self.touch.owner.is_none()
            && let Some(at) = self.input.pointer
        {
            self.cursor = CursorIcon::Text;
            let view = self.auto_scroll_selection(scope, at.1);
            let target = view.map_or(at, |v| (at.0, at.1.clamp(v.y, v.bottom())));
            if let Some(point) = self.text_point_at(renderer, scope, target, Some(anchor_idx)) {
                sel.caret = point;
            }
        }
        let Some((caret_idx, caret_node)) = find_selectable(&self.selectables, sel.caret.id) else {
            self.text_selection = None;
            self.text_dragging = false;
            return;
        };
        sel.anchor = self.clamp_point(sel.anchor, anchor_node);
        sel.caret = self.clamp_point(sel.caret, caret_node);
        if self.touch.owner == Some(sel.anchor.id) && sel.anchor.id == sel.caret.id {
            let mut cursor = Cursor {
                anchor: sel.anchor.offset,
                caret: sel.caret.offset,
            };
            if let Some((end, at)) = self.touch.drag {
                cursor = move_end(cursor, end, self.text_offset(renderer, anchor_node, at));
            }
            match self.touch.command.take() {
                Some(EditCommand::Copy) => {
                    let text = &self.text_of_node(anchor_node)[cursor.selection()];
                    self.clipboard = Some(text.to_owned());
                    self.touch.owner = None;
                }
                Some(EditCommand::SelectAll) => {
                    cursor = Cursor::all(self.text_of_node(anchor_node));
                }
                _ => {}
            }
            sel.anchor.offset = cursor.anchor;
            sel.caret.offset = cursor.caret;
        }
        if self.input.keys.contains(&Key::Escape) {
            sel.anchor = sel.caret;
            self.text_dragging = false;
        }
        let (start, end) = ordered_endpoints((anchor_idx, sel.anchor.offset), (caret_idx, sel.caret.offset));
        let mut has_any = false;
        for i in start.0..=end.0 {
            let (_, node) = self.selectables[i];
            if self.selection_scope(node) != scope {
                continue;
            }
            let len = self.text_of_node(node).len();
            let range = node_selection_range(i, len, start, end);
            if !range.is_empty() {
                has_any = true;
                if let Content::Text { selection, .. } = &mut self.elements[node as usize] {
                    *selection = range.start as u32..range.end as u32;
                }
            }
        }
        if has_any {
            self.claim_keys(KeySet::of(&[Key::Escape, Key::Copy]));
            if self.input.keys.contains(&Key::Copy) && self.focus.is_none() {
                self.clipboard = Some(self.collect_selected_text(scope, start, end));
            }
        }
        if self.touch.owner == Some(sel.anchor.id) && sel.anchor.id == sel.caret.id && has_any {
            let range = start.1..end.1;
            let ends = [(range.start, false), (range.end, true)]
                .map(|(pos, end)| Some(self.text_point(renderer, anchor_node, pos, end)));
            self.touch.write(false, ends, false);
        }
        self.text_selection = Some(sel);
    }

    fn handle_text_press(&mut self, renderer: &Renderer, hit: Option<((Id, u32), (f32, f32))>) {
        self.text_dragging = false;
        if let Some(((id, node), at)) = hit {
            let pos = self.text_offset(renderer, node, at);
            let s = self.text_of_node(node);
            let sel = match self.clicks {
                2 => {
                    let word = crate::edit::word_at(s, pos);
                    TextSelection {
                        anchor: TextPoint {
                            id,
                            offset: word.start,
                        },
                        caret: TextPoint {
                            id,
                            offset: word.end,
                        },
                    }
                }
                n if n >= 3 => self.triple_click_selection(id, node),
                _ => self.click_selection(node, TextPoint { id, offset: pos }),
            };
            self.text_selection = Some(sel);
            self.text_dragging = !self.input.touch;
            return;
        }
        if !self.input.touch
            && let Some(at) = self.input.pointer
            && let Some(scope) = self.empty_space_scope()
            && let Some(point) = self.text_point_at(renderer, scope, at, None)
            && let Some((_, node)) = find_selectable(&self.selectables, point.id)
        {
            self.text_selection = Some(self.click_selection(node, point));
            self.text_dragging = true;
            return;
        }
        self.text_selection = None;
    }

    fn click_selection(&self, node: u32, point: TextPoint) -> TextSelection {
        if self.input.shift
            && let Some(prev) = self.text_selection
            && let Some((_, anchor_node)) = find_selectable(&self.selectables, prev.anchor.id)
            && self.selection_scope(anchor_node) == self.selection_scope(node)
        {
            return TextSelection {
                anchor: prev.anchor,
                caret: point,
            };
        }
        TextSelection::collapsed(point.id, point.offset)
    }

    pub(super) fn text_of_node(&self, node: u32) -> &str {
        match &self.elements[node as usize] {
            Content::Text { text, .. } => &self.strings[text.start as usize..text.end as usize],
            _ => "",
        }
    }

    /// Window x, line top and bottom of a byte position. At a line break, `end` picks the earlier
    /// line.
    fn text_point(&self, renderer: &Renderer, node: u32, pos: usize, end: bool) -> End {
        let Some(rows) = self.text_rows(renderer, node) else {
            return (0.0, 0.0, 0.0);
        };
        let lines = rows.lines();
        let at = rows.start + pos;
        let row = (lines.iter())
            .position(|&(_, b)| {
                if end {
                    at <= b as usize
                } else {
                    at < b as usize
                }
            })
            .unwrap_or(lines.len() - 1);
        let (a, b, dir, start) = rows.row(renderer, row);
        let x = start
            + renderer.font_system().caret_x(
                rows.face,
                &self.strings[a..b],
                dir,
                at.clamp(a, b) - a,
            );
        let y = rows.top + row as f32 * rows.advance;
        (x, y, y + rows.line)
    }

    /// Nearest byte position to a window point.
    pub(super) fn text_offset(&self, renderer: &Renderer, node: u32, (x, y): (f32, f32)) -> usize {
        let Some(rows) = self.text_rows(renderer, node) else {
            return 0;
        };
        // Negative becomes 0: above the top is the first line.
        let last = rows.lines().len() - 1;
        let row = (((y - rows.top) / rows.advance).floor() as usize).min(last);
        let (a, b, dir, start) = rows.row(renderer, row);
        let pos = renderer
            .font_system()
            .index_at(rows.face, &self.strings[a..b], dir, x - start);
        a + pos - rows.start
    }

    /// `None` if not a text node.
    fn text_rows<'c>(&'c self, renderer: &Renderer, node: u32) -> Option<TextRows<'c>> {
        let Content::Text {
            text,
            font,
            line_height,
            lines,
            align,
            ..
        } = &self.elements[node as usize]
        else {
            return None;
        };
        let (face, lh) = (*font, *line_height);
        let n = &self.tree.nodes[node as usize];
        let m = renderer.font_system().metrics(face);
        let line = (m.ascent + m.descent).ceil();
        Some(TextRows {
            strings: &self.strings,
            start: text.start as usize,
            whole: (text.start, text.end),
            lines: &self.lines[lines.start as usize..lines.end as usize],
            face,
            align: *align,
            left: n.rect.x + n.style.padding.left,
            top: n.rect.y + n.style.padding.top,
            inner: n.rect.w - n.style.padding.left - n.style.padding.right,
            line,
            advance: crate::wrap::line_advance_scaled(line, face.size, lh),
        })
    }
}

/// Laid-out lines of a text node, for mapping bytes and coordinates.
struct TextRows<'c> {
    strings: &'c str,
    /// Start of the text in `strings`.
    start: usize,
    /// Range of the whole text: the only line when unwrapped.
    whole: (u32, u32),
    /// Line ranges in `strings`, empty when unwrapped.
    lines: &'c [(u32, u32)],
    face: Font,
    align: crate::style::Align,
    /// Content top left and width, in window coordinates.
    left: f32,
    top: f32,
    inner: f32,
    /// Line height and gap.
    line: f32,
    advance: f32,
}

impl TextRows<'_> {
    fn lines(&self) -> &[(u32, u32)] {
        if self.lines.is_empty() {
            std::slice::from_ref(&self.whole)
        } else {
            self.lines
        }
    }

    /// A row's range in `strings`, direction and starting x.
    fn row(&self, renderer: &Renderer, row: usize) -> (usize, usize, cpui_render::Direction, f32) {
        let (a, b) = self.lines()[row];
        let (a, b) = (a as usize, b as usize);
        let whole_end = self.whole.1 as usize;
        let dir = crate::wrap::paragraph_dir(&self.strings[self.start..whole_end], a - self.start);
        let free = (self.inner
            - renderer
                .font_system()
                .measure(self.face, &self.strings[a..b]))
        .max(0.0);
        (
            a,
            b,
            dir,
            self.left + crate::wrap::align_offset(self.align, free, dir),
        )
    }
}
