//! Pointer: hover, clicks, drags, scroll routing and which popup a press falls in.

use std::time::Duration;

use cpui_render::Rect;

use super::Context;
use crate::id::Id;
use crate::platform::Instant;

/// Longest gap within a double click.
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(500);
/// Largest distance within a double click, in logical pixels.
const DOUBLE_CLICK_DISTANCE: f32 = 4.0;

impl Context {
    /// Returns whether pointer motion changed the hover, requiring a redraw.
    ///
    /// # Examples
    ///
    /// ```
    /// # struct Hello;
    /// # impl cpui::App for Hello {
    /// #     fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
    /// #         ui.button("Hello");
    /// #     }
    /// # }
    /// # fn main() -> Result<(), cpui::Error> {
    /// # let mut target = cpui::Offscreen::new(200.0, 100.0, 1.0)?;
    /// # let mut ctx = cpui::Context::new(cpui::Theme::light());
    /// # let mut app = Hello;
    /// # ctx.frame(&mut target, &mut app);
    /// ctx.input.pointer = Some((10.0, 10.0));
    /// if ctx.hover_changed() {
    ///     ctx.frame(&mut target, &mut app);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn hover_changed(&self) -> bool {
        self.topmost(&self.hits).map(|(id, _)| id) != self.hot
            || self.scrollers_under_pointer() != self.hot_scroll
    }

    pub(super) fn scrollers_under_pointer(&self) -> [Option<Id>; 2] {
        [&self.scroll_hits, &self.scroll_hits_x].map(|hits| self.topmost(hits).map(|(id, _)| id))
    }

    /// Returns whether the hovered widget handles drags, so touch movement should not scroll.
    ///
    /// # Examples
    ///
    /// ```
    /// # struct Hello;
    /// # impl cpui::App for Hello {
    /// #     fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
    /// #         ui.button("Hello");
    /// #     }
    /// # }
    /// # fn main() -> Result<(), cpui::Error> {
    /// # let mut target = cpui::Offscreen::new(200.0, 100.0, 1.0)?;
    /// # let mut ctx = cpui::Context::new(cpui::Theme::light());
    /// # let mut app = Hello;
    /// # ctx.frame(&mut target, &mut app);
    /// ctx.input.pointer = Some((10.0, 10.0));
    /// // Finger movement scrolls unless the widget under it handles dragging.
    /// let scroll_by_touch = !ctx.pointer_grabbed();
    /// assert!(scroll_by_touch);
    /// # Ok(())
    /// # }
    /// ```
    pub fn pointer_grabbed(&self) -> bool {
        (self.topmost(&self.hits)).is_some_and(|(id, _)| self.grabbers.contains(&id))
    }

    /// Scroll area being dragged or flinging.
    pub(crate) fn scrolling(&self) -> Option<Id> {
        self.inertia.target().or_else(|| self.wheel.as_ref().map(|w| w.id))
    }

    /// `top` is the topmost widget under the pointer and its layer.
    pub(super) fn route_scroll(&mut self, top: Option<(Id, u16)>, now: Instant) {
        let (mut dx, mut dy) = (self.input.scroll_x, self.input.scroll);
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        let layer = top.map_or(0, |(_, layer)| layer);
        let mut vertical = self.scroll_target(&self.scroll_hits, dy, layer);
        let mut horizontal = self.scroll_target(&self.scroll_hits_x, dx, layer);
        if self.input.touch_scroll {
            // A drag keeps the axis it started with.
            let sideways = match self.inertia.dragging() {
                Some(id) => self.scroll.get(&id).is_some_and(|state| state.horizontal),
                None => horizontal.is_some() && (dx.abs() > dy.abs() || vertical.is_none()),
            };
            if sideways {
                dy = 0.0;
                vertical = None;
            } else {
                dx = 0.0;
                horizontal = None;
            }
        } else if vertical.is_none() && dx == 0.0 {
            let vertical_area = self.topmost(&self.scroll_hits);
            if vertical_area.is_none_or(|(_, above)| above < layer) {
                // Only a horizontal area: the vertical wheel scrolls it.
                (dx, dy) = (dy, 0.0);
                horizontal = self.scroll_target(&self.scroll_hits_x, dx, layer);
            }
        }
        for (id, delta) in [(vertical, dy), (horizontal, dx)] {
            if let Some(id) = id
                && delta != 0.0
                && let Some(state) = self.scroll.get_mut(&id)
            {
                let max = (state.extent - state.viewport).max(0.0);
                let before = state.offset;
                if self.wheel_lines && !state.horizontal && self.theme.motion > 0.0
                    && !self.input.touch_scroll && !self.input.down
                {
                    self.queue_wheel(id, delta, before, max);
                    continue;
                }
                state.offset = (before + delta).clamp(0.0, max);
                if delta < 0.0 {
                    state.stick = false;
                }
                if self.input.touch_scroll {
                    self.inertia.drag(id, state.offset - before, now);
                }
            }
        }
    }

    fn scroll_target(&self, hits: &[(Id, Rect, u16)], delta: f32, layer: u16) -> Option<Id> {
        let (x, y) = self.input.pointer?;
        let (_, top_layer) = self.topmost(hits)?;
        if delta == 0.0 || top_layer < layer {
            return None;
        }
        // Try nested areas first. A fitting card or a list at its edge leaves the wheel to
        // the containing scroll area. An overlay still shields the layers behind it.
        hits.iter().rev().find_map(|&(id, rect, current_layer)| {
            if current_layer != top_layer || !rect.contains(x, y) {
                return None;
            }
            let state = self.scroll.get(&id)?;
            let max = (state.extent - state.viewport).max(0.0);
            let movable = if delta < 0.0 {
                state.offset > 0.0
            } else {
                state.offset < max
            };
            movable.then_some(id)
        })
    }

    /// Releasing on the pressed widget clicks it.
    pub(super) fn release(&mut self) {
        self.clicked = self.active.filter(|&a| self.hot == Some(a));
        self.active = None;
    }

    /// Extends the click count if within [`DOUBLE_CLICK_TIME`] and [`DOUBLE_CLICK_DISTANCE`].
    pub(super) fn count_click(&mut self, now: Instant) {
        let at = self.input.pointer.unwrap_or_default();
        let near = self.last_press.is_some_and(|(t, p)| {
            now.saturating_duration_since(t) <= DOUBLE_CLICK_TIME
                && (at.0 - p.0).abs() <= DOUBLE_CLICK_DISTANCE
                && (at.1 - p.1).abs() <= DOUBLE_CLICK_DISTANCE
        });
        self.clicks = if near { self.clicks + 1 } else { 1 };
        self.last_press = Some((now, at));
    }

    /// Held and moved from the press position.
    pub(crate) fn dragged(&self) -> bool {
        let pressed_at = self.last_press.map(|(_, at)| at);
        self.input.down && self.input.pointer != pressed_at
    }

    /// Higher layers win, then later declarations.
    pub(super) fn topmost(&self, hits: &[(Id, Rect, u16)]) -> Option<(Id, u16)> {
        let (x, y) = self.input.pointer?;
        let mut best: Option<(Id, u16)> = None;
        for &(id, rect, layer) in hits {
            if rect.contains(x, y) && best.is_none_or(|(_, top)| layer >= top) {
                best = Some((id, layer));
            }
        }
        best
    }

    /// Returns whether this press is in `panel` or a popup opened from it, by the last layout.
    pub(crate) fn press_inside(&self, panel: Id) -> bool {
        let Some((_, mut layer)) = self.topmost(&self.hits) else {
            return false;
        };
        let Some(own) = (self.hits.iter()).find(|h| h.0 == panel).map(|h| h.2) else {
            return false;
        };
        loop {
            if layer == own {
                return true;
            }
            if layer < own {
                return false;
            }
            layer = self.layer_parents[usize::from(layer)];
        }
    }
}
