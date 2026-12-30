//! Scroll areas and scrollbars, shared by `Ui::scroll`, virtual lists, tables and popups.

use super::{Kind, Ui};
use crate::context::ScrollState;
use crate::element::Content;
use crate::id::Id;
use crate::layout::Pin;
use crate::style::Style;

/// Logical pixels, as are the two below.
const BAR: f32 = 6.0;
const BAR_INSET: f32 = 2.0;
const BAR_MIN: f32 = 24.0;

/// The thumb's offset and length and the track length; `None` if the content fits.
fn thumb_of(state: &ScrollState) -> Option<(f32, f32, f32)> {
    let (view, extent) = (state.viewport, state.extent);
    let side = if state.horizontal {
        state.frame.w
    } else {
        state.frame.h
    };
    let track = side - 2.0 * BAR_INSET;
    if extent <= view || view <= 0.0 || track <= 0.0 {
        return None;
    }
    let len = (track * view / extent).max(BAR_MIN).min(track);
    let top = (track - len) * (state.offset / (extent - view)).clamp(0.0, 1.0);
    Some((top, len, track))
}

impl<'a> Ui<'a> {
    pub(crate) fn scroll_area<R>(&mut self, style: Style, f: impl FnOnce(&mut Ui<'a>) -> R) -> R {
        self.scroll_area_mode(style, false, f)
    }

    pub(crate) fn scroll_area_mode<R>(
        &mut self,
        style: Style,
        stick_to_bottom: bool,
        f: impl FnOnce(&mut Ui<'a>) -> R,
    ) -> R {
        let id = self.next_id(Kind::Scroll);
        let state = self.scroll_state(id);
        let node = self.open(
            Style {
                clip: true,
                ..style
            },
            Content::Box,
        );
        self.ctx.tree.nodes[node as usize].scroll = state.offset;
        self.ctx.scrollers.push((id, node, stick_to_bottom));
        let result = self.nested(id, f);
        self.scrollbar(id, state);
        self.ctx.tree.close();
        result
    }

    /// Scrolls a scroll area (identified by its [`Response`]) to the bottom and re-pins stick mode.
    pub fn scroll_to_bottom(&mut self, response: &super::Response) {
        self.ctx.cancel_wheel(response.id);
        if let Some(state) = self.ctx.scroll.get_mut(&response.id) {
            let max = (state.extent - state.viewport).max(0.0);
            state.offset = max;
            state.stick = true;
            for &(id, node, _) in &self.ctx.scrollers {
                if id == response.id {
                    self.ctx.tree.nodes[node as usize].scroll = max;
                }
            }
            self.ctx.relayout = true;
        }
    }

    /// Returns whether a scroll area is scrolled up away from the bottom by more than 48px.
    pub fn is_scrolled_up(&self, response: &super::Response) -> bool {
        self.is_scrolled_up_by(response, 48.0)
    }

    /// Returns whether a scroll area is scrolled up away from the bottom by more than `threshold`px.
    pub fn is_scrolled_up_by(&self, response: &super::Response, threshold: f32) -> bool {
        self.ctx.scroll.get(&response.id).is_some_and(|state| {
            let max = (state.extent - state.viewport).max(0.0);
            max > threshold && (max - state.offset) > threshold
        })
    }

    /// Returns `(offset, viewport, extent)` for a scroll area from the last layout pass.
    pub fn scroll_metrics(&self, response: &super::Response) -> Option<(f32, f32, f32)> {
        self.ctx
            .scroll
            .get(&response.id)
            .map(|s| (s.offset, s.viewport, s.extent))
    }

    /// Returns the viewport rectangle of a scroll area from the last layout pass.
    pub fn scroll_rect(&self, response: &super::Response) -> cpui_render::Rect {
        self.ctx
            .scroll
            .get(&response.id)
            .map_or(cpui_render::Rect::new(0.0, 0.0, 0.0, 0.0), |s| s.frame)
    }

    /// The portion of a scroll viewport visible through its ancestors' clips.
    pub fn scroll_visible_rect(&self, response: &super::Response) -> Option<cpui_render::Rect> {
        self.ctx
            .scroll_hits
            .iter()
            .chain(&self.ctx.scroll_hits_x)
            .find(|(id, _, _)| *id == response.id)
            .map(|(_, rect, _)| *rect)
    }

    /// Scrolls a scroll area to a specific logical pixel offset, detaching stick-to-bottom.
    /// Returns `true` if the scroll state was ready and updated.
    pub fn scroll_to_offset(&mut self, response: &super::Response, offset: f32) -> bool {
        self.ctx.cancel_wheel(response.id);
        if let Some(state) = self.ctx.scroll.get_mut(&response.id) {
            let max = (state.extent - state.viewport).max(0.0);
            if state.extent <= 0.0 {
                return false;
            }
            let clamped = offset.clamp(0.0, max);
            state.offset = clamped;
            state.stick = clamped >= max - 2.0;
            for &(id, node, _) in &self.ctx.scrollers {
                if id == response.id {
                    self.ctx.tree.nodes[node as usize].scroll = clamped;
                }
            }
            self.ctx.relayout = true;
            return true;
        }
        false
    }

    /// Shifts a scroll area's offset by `delta` logical pixels (for example when content above the
    /// viewport changes height or older rows are prepended) without cancelling an active smooth
    /// mouse-wheel glide. Returns the new clamped offset when changed.
    pub fn shift_scroll_offset(&mut self, response: &super::Response, delta: f32) -> Option<f32> {
        if delta.abs() <= 0.01 {
            return None;
        }
        let state = self.ctx.scroll.get_mut(&response.id)?;
        if state.extent <= 0.0 {
            return None;
        }
        let max = (state.extent - state.viewport).max(0.0);
        let next = (state.offset + delta).clamp(0.0, max);
        if (next - state.offset).abs() <= 0.01 {
            return None;
        }
        state.offset = next;
        state.stick = next >= max - 2.0;
        for &(id, node, _) in &self.ctx.scrollers {
            if id == response.id {
                self.ctx.tree.nodes[node as usize].scroll = next;
            }
        }
        self.ctx.relayout = true;
        Some(next)
    }

    /// Last frame's state of scroll area `id`, first applying a scrollbar drag.
    pub(super) fn scroll_state(&mut self, id: Id) -> ScrollState {
        let thumb = id.with("thumb");
        let ctx = &mut *self.ctx;
        let Some(state) = ctx.scroll.get_mut(&id) else {
            return ScrollState::default();
        };
        let (Some((start, len, track)), Some((x, y))) = (thumb_of(state), ctx.input.pointer) else {
            return *state;
        };
        let at = if state.horizontal {
            x - state.frame.x - BAR_INSET
        } else {
            y - state.frame.y - BAR_INSET
        };
        if ctx.input.pressed && ctx.hot == Some(thumb) {
            state.grab = at - start;
        } else if ctx.active == Some(thumb) && track > len {
            let t = ((at - state.grab) / (track - len)).clamp(0.0, 1.0);
            state.offset = t * (state.extent - state.viewport);
            state.stick = false;
        }
        *state
    }

    /// Places the scrollbar of the open area `id`, shown on overflow while hovered, dragged or
    /// swiped.
    pub(super) fn scrollbar(&mut self, id: Id, state: ScrollState) {
        let Some((start, len, _)) = thumb_of(&state) else {
            return;
        };
        let thumb = id.with("thumb");
        // Read directly rather than through `respond`: like `scroll_state`, a disabled scope
        // still scrolls.
        let ctx = &mut *self.ctx;
        let (hovered, pressed) = (ctx.hot == Some(thumb), ctx.active == Some(thumb));
        let shown = ctx.hot_scroll.contains(&Some(id)) || pressed || ctx.scrolling() == Some(id);
        let alpha = ctx.animate(thumb, 0, if shown { 1.0 } else { 0.0 });
        if alpha <= 0.0 {
            return;
        }
        let strength = if hovered || pressed { 0.5 } else { 0.3 };
        let color = self.ctx.theme.foreground.alpha(strength * alpha);
        let style = Style::default().bg(color).rounded(BAR / 2.0);
        let (size, pin) = if state.horizontal {
            let pin = Pin::Bottom {
                left: BAR_INSET + start,
                bottom: BAR_INSET,
            };
            ((len, BAR), pin)
        } else {
            let pin = Pin::Right {
                right: BAR_INSET,
                top: BAR_INSET + start,
            };
            ((BAR, len), pin)
        };
        let node = self.ctx.tree.pinned(style, size, pin);
        self.ctx.elements.push(Content::Box);
        self.ctx.widgets.push((thumb, node));
        self.ctx.grabbers.push(thumb);
    }
}
