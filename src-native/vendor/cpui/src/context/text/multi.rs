//! Multi-node text selection helpers: scoping, 2D pointer mapping, auto-scroll and copy joining.

use cpui_render::{Rect, Renderer};

use super::super::Context;
use super::{TextPoint, TextSelection, clamp_byte_offset};
use crate::id::Id;
use crate::layout::NONE;
use crate::style::Direction;

/// Layer and outermost scroll area containing a selectable text node.
pub(super) type Scope = (u16, Option<Id>);

impl Context {
    /// Returns the selection scope `(layer, outermost_scroll)` of `node`.
    pub(super) fn selection_scope(&self, node: u32) -> Scope {
        let layer = self.layers[node as usize];
        let mut scroll = None;
        let mut cur = node;
        while cur != NONE && self.layers[cur as usize] == layer {
            if let Some(&(id, _, _)) = self.scrollers.iter().find(|&&(_, s, _)| s == cur) {
                scroll = Some(id);
            }
            cur = self.tree.nodes[cur as usize].parent;
        }
        (layer, scroll)
    }

    /// Returns whether `ancestor` is `node` or an ancestor of `node` in the same layer.
    pub(super) fn is_same_layer_ancestor(&self, ancestor: u32, node: u32) -> bool {
        let layer = self.layers[ancestor as usize];
        if self.layers[node as usize] != layer {
            return false;
        }
        let mut cur = node;
        while cur != NONE && self.layers[cur as usize] == layer {
            if cur == ancestor {
                return true;
            }
            cur = self.tree.nodes[cur as usize].parent;
        }
        false
    }

    /// When a press lands on empty space (not directly on a selectable text node), returns the
    /// selection scope if the press is inside a non-interactive container holding selectable text.
    pub(super) fn empty_space_scope(&self) -> Option<Scope> {
        if let Some(hot_id) = self.hot {
            if self.grabbers.contains(&hot_id)
                || self.editables.contains(&hot_id)
                || self.focusables.iter().any(|&(id, _)| id == hot_id)
                || self.menu_items.iter().any(|&(id, _)| id == hot_id)
            {
                return None;
            }
            let hot_node = self
                .widgets
                .iter()
                .rev()
                .find(|&&(id, _)| id == hot_id)
                .map(|&(_, n)| n)?;
            let child = self
                .selectables
                .iter()
                .find(|&&(_, n)| self.is_same_layer_ancestor(hot_node, n))
                .map(|&(_, n)| n)?;
            return Some(self.selection_scope(child));
        }
        let scroll_id = self.hot_scroll[0].or(self.hot_scroll[1])?;
        let scroll_node = self
            .scrollers
            .iter()
            .find(|&&(id, _, _)| id == scroll_id)
            .map(|&(_, n, _)| n)?;
        let child = self
            .selectables
            .iter()
            .find(|&&(_, n)| self.is_same_layer_ancestor(scroll_node, n))
            .map(|&(_, n)| n)?;
        Some(self.selection_scope(child))
    }

    /// Triple-click selection: selects the full wrapping `flow` paragraph if `node` lives inside
    /// one, otherwise selects the whole `node`.
    pub(super) fn triple_click_selection(&self, id: Id, node: u32) -> TextSelection {
        let scope = self.selection_scope(node);
        let flow = self.enclosing_flow(node);
        if let Some(flow_node) = flow {
            let mut first: Option<(Id, u32)> = None;
            let mut last: Option<(Id, u32)> = None;
            for &(sid, snode) in &self.selectables {
                if self.selection_scope(snode) == scope
                    && self.is_same_layer_ancestor(flow_node, snode)
                {
                    if first.is_none() {
                        first = Some((sid, snode));
                    }
                    last = Some((sid, snode));
                }
            }
            if let (Some((fid, _)), Some((lid, lnode))) = (first, last) {
                return TextSelection {
                    anchor: TextPoint { id: fid, offset: 0 },
                    caret: TextPoint {
                        id: lid,
                        offset: self.text_of_node(lnode).len(),
                    },
                };
            }
        }
        TextSelection {
            anchor: TextPoint { id, offset: 0 },
            caret: TextPoint {
                id,
                offset: self.text_of_node(node).len(),
            },
        }
    }

    fn enclosing_flow(&self, node: u32) -> Option<u32> {
        let layer = self.layers[node as usize];
        let mut cur = self.tree.nodes[node as usize].parent;
        for _ in 0..3 {
            if cur == NONE || self.layers[cur as usize] != layer {
                break;
            }
            let style = self.tree.nodes[cur as usize].style;
            if style.direction == Direction::Row && style.wrap {
                return Some(cur);
            }
            cur = self.tree.nodes[cur as usize].parent;
        }
        None
    }

    /// Auto-scrolls the scope's vertical scroll area when dragging past its top or bottom edge,
    /// returning the visible viewport rect of that scroll area (if any).
    pub(super) fn auto_scroll_selection(&mut self, scope: Scope, py: f32) -> Option<Rect> {
        let scroll_id = scope.1?;
        let scroll_node = self
            .scrollers
            .iter()
            .find(|&&(id, _, _)| id == scroll_id)
            .map(|&(_, n, _)| n)?;
        let view = self.clips[scroll_node as usize]
            .intersect(self.tree.nodes[scroll_node as usize].rect);
        if view.w <= 0.0 || view.h <= 0.0 {
            return None;
        }
        if let Some(state) = self.scroll.get_mut(&scroll_id)
            && !state.horizontal
            && state.extent > state.viewport
        {
            let max = (state.extent - state.viewport).max(0.0);
            let overshoot = if py < view.y {
                -(view.y - py)
            } else if py > view.bottom() {
                py - view.bottom()
            } else {
                0.0
            };
            if overshoot != 0.0 {
                let speed = overshoot.signum() * overshoot.abs().clamp(4.0, 48.0) * 14.0;
                let next = (state.offset + speed * self.dt).clamp(0.0, max);
                if (next - state.offset).abs() > 0.01 {
                    state.offset = next;
                    if overshoot < 0.0 {
                        state.stick = false;
                    }
                }
                if (overshoot < 0.0 && state.offset > 0.0)
                    || (overshoot > 0.0 && state.offset < max)
                {
                    self.repaint = true;
                }
            }
        }
        Some(view)
    }

    /// Maps window coordinates `at` to the nearest `(Id, byte_offset)` within `scope`.
    pub(super) fn text_point_at(
        &self,
        renderer: &Renderer,
        scope: Scope,
        at: (f32, f32),
        anchor_idx: Option<usize>,
    ) -> Option<TextPoint> {
        let (px, py) = at;
        let mut visible: Vec<(usize, Id, u32, Rect)> = Vec::new();
        for (idx, &(id, node)) in self.selectables.iter().enumerate() {
            if self.selection_scope(node) != scope {
                continue;
            }
            let rect = self.tree.nodes[node as usize].rect;
            let vis = self.clips[node as usize].intersect(rect);
            if vis.w > 0.0 && vis.h > 0.0 {
                visible.push((idx, id, node, vis));
            }
        }
        if visible.is_empty() {
            return None;
        }
        // 1. Direct containment (prefer topmost / latest declared).
        if let Some(&(_, id, node, _)) = visible.iter().rev().find(|(_, _, _, v)| v.contains(px, py))
        {
            return Some(TextPoint {
                id,
                offset: self.text_offset(renderer, node, at),
            });
        }
        // 2. Same horizontal band: closest horizontal selectable on this visual line.
        let mut band_best: Option<(Id, u32, f32, f32)> = None;
        for &(_, id, node, vis) in &visible {
            if vis.y <= py && py <= vis.bottom() {
                let dx = if px < vis.x {
                    vis.x - px
                } else if px > vis.right() {
                    px - vis.right()
                } else {
                    0.0
                };
                let dy = (py - (vis.y + vis.h * 0.5)).abs();
                let better = band_best.is_none_or(|(_, _, bdx, bdy)| {
                    dx < bdx - 0.5 || ((dx - bdx).abs() <= 0.5 && dy < bdy)
                });
                if better {
                    band_best = Some((id, node, dx, dy));
                }
            }
        }
        if let Some((id, node, _, _)) = band_best {
            return Some(TextPoint {
                id,
                offset: self.text_offset(renderer, node, at),
            });
        }
        // 3. Vertical gap: snap cleanly to the boundary between the block above and below.
        let above = visible.iter().rfind(|(_, _, _, v)| v.bottom() < py);
        let below = visible.iter().find(|(_, _, _, v)| v.y > py);
        match (above, below) {
            (None, Some(&(_, id, _, _))) => Some(TextPoint { id, offset: 0 }),
            (Some(&(_, id, node, _)), None) => Some(TextPoint {
                id,
                offset: self.text_of_node(node).len(),
            }),
            (Some(&(_, aid, anode, _)), Some(&(bidx, bid, _, _))) => {
                if anchor_idx.is_some_and(|ai| ai >= bidx) {
                    Some(TextPoint { id: bid, offset: 0 })
                } else {
                    Some(TextPoint {
                        id: aid,
                        offset: self.text_of_node(anode).len(),
                    })
                }
            }
            (None, None) => None,
        }
    }

    /// Joins all selected text ranges across `start..=end` in `scope`, choosing separators from
    /// each consecutive pair's lowest common layout container.
    pub(super) fn collect_selected_text(
        &self,
        scope: Scope,
        start: (usize, usize),
        end: (usize, usize),
    ) -> String {
        let mut out = String::new();
        let mut prev_node: Option<u32> = None;
        for i in start.0..=end.0 {
            let (_, node) = self.selectables[i];
            if self.selection_scope(node) != scope {
                continue;
            }
            let text = self.text_of_node(node);
            let range = node_selection_range(i, text.len(), start, end);
            if range.is_empty() {
                continue;
            }
            if let Some(prev) = prev_node {
                out.push_str(self.separator_between(prev, node));
            }
            out.push_str(&text[range]);
            prev_node = Some(node);
        }
        out
    }

    /// Chooses the clipboard join separator between two consecutive selected text nodes based on
    /// their lowest common ancestor's layout axis:
    /// - wrapping row (`ui.flow()`) or tight inline row (syntax tokens, gap <= 2.5px): `""`
    /// - wide horizontal row (table columns): `"\t"`
    /// - vertical column (paragraphs, code lines, table rows, messages): `"\n"`
    fn separator_between(&self, a: u32, b: u32) -> &'static str {
        let Some(lca) = self.lowest_common_ancestor(a, b) else {
            return "\n";
        };
        let style = self.tree.nodes[lca as usize].style;
        if style.direction == Direction::Row {
            let gap = style.gap_x.unwrap_or(style.gap);
            if style.wrap || gap <= 2.5 { "" } else { "\t" }
        } else {
            "\n"
        }
    }

    fn lowest_common_ancestor(&self, a: u32, b: u32) -> Option<u32> {
        let mut ancestors = Vec::new();
        let mut cur = self.tree.nodes[a as usize].parent;
        while cur != NONE {
            ancestors.push(cur);
            cur = self.tree.nodes[cur as usize].parent;
        }
        let mut cur = self.tree.nodes[b as usize].parent;
        while cur != NONE {
            if ancestors.contains(&cur) {
                return Some(cur);
            }
            cur = self.tree.nodes[cur as usize].parent;
        }
        None
    }

    /// Clamps a `TextPoint`'s offset to a valid UTF-8 char boundary in its node.
    pub(super) fn clamp_point(&self, point: TextPoint, node: u32) -> TextPoint {
        TextPoint {
            id: point.id,
            offset: clamp_byte_offset(self.text_of_node(node), point.offset),
        }
    }
}

/// Byte range selected inside selectable `idx` given ordered `(start_idx, start_off)` and
/// `(end_idx, end_off)`.
pub(super) fn node_selection_range(
    idx: usize,
    len: usize,
    start: (usize, usize),
    end: (usize, usize),
) -> std::ops::Range<usize> {
    if start.0 == end.0 {
        start.1.min(len)..end.1.min(len)
    } else if idx == start.0 {
        start.1.min(len)..len
    } else if idx == end.0 {
        0..end.1.min(len)
    } else {
        0..len
    }
}
