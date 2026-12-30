use std::time::Duration;

use cpui::{Rect, Response, Ui};

const PAGE_SIZE: usize = 20;
const LOAD_THRESHOLD: f32 = 640.0;
const BOTTOM_SLACK: f32 = 24.0;

#[cfg(test)]
#[path = "timeline_window_tests.rs"]
mod tests;

#[derive(Clone, Copy)]
pub struct ReadingPosition {
    count: usize,
    offset: f32,
}

#[derive(Clone, Copy)]
struct Anchor {
    /// Global exchange index (`start <= index < start + exchanges.len()`).
    index: usize,
    /// Layout distance from the first rendered exchange (`exchanges[pos].y - exchanges[0].y`).
    /// Independent of scroll offset and frame-lag from wheel/inertia updates.
    top_from_start: f32,
}

struct Jump {
    index: usize,
    from: Option<f32>,
}

struct SendScroll {
    from: f32,
    started_at: Option<Duration>,
}

#[derive(Default)]
pub struct HistoryWindow {
    last_extent: Option<f32>,
    last_offset: f32,
    count: usize,
    prepend_extent: Option<f32>,
    restore_offset: Option<f32>,
    reading_offset: Option<f32>,
    anchor: Option<Anchor>,
    prepending: bool,
    jump: Option<Jump>,
    jump_id: usize,
    send_scroll: Option<SendScroll>,
}

impl HistoryWindow {
    pub(crate) fn adopt_preview(&mut self, preview: &Self) {
        // A reader who scrolled up should keep the same distance from the
        // bottom when the older messages are inserted above the preview.
        if preview.reading_offset.is_some() {
            self.prepend_extent = preview.last_extent;
            self.anchor = None;
            self.prepending = false;
        }
    }

    pub fn start(&self, total: usize) -> usize {
        total.saturating_sub(self.count.max(PAGE_SIZE))
    }

    pub fn is_anchored(&self, index: usize) -> bool {
        self.anchor.is_some_and(|a| a.index == index)
    }

    pub fn reading_position(&self) -> Option<ReadingPosition> {
        self.reading_offset
            .or(self.restore_offset)
            .map(|offset| ReadingPosition {
                count: self.count,
                offset,
            })
    }

    pub fn restore(&mut self, position: Option<ReadingPosition>) {
        if let Some(position) = position {
            self.count = position.count;
            self.restore_offset = Some(position.offset);
            self.anchor = None;
            self.prepending = false;
        }
    }

    pub fn jump_to(&mut self, ui: &mut Ui<'_>, scroll: &Response, total: usize, index: usize) {
        self.jump_id += 1;
        self.jump = Some(Jump { index, from: None });
        self.anchor = None;
        self.prepending = false;
        if index < self.start(total) {
            self.count = total - index;
            self.prepend_extent = ui.scroll_metrics(scroll).map(|(_, _, extent)| extent);
            ui.request_relayout();
        }
        ui.request_repaint();
    }

    pub fn follow_bottom(&mut self) {
        self.jump = None;
        self.reading_offset = None;
        self.send_scroll = None;
        self.anchor = None;
        self.prepending = false;
    }

    pub fn begin_send_scroll(&mut self) {
        self.jump = None;
        self.reading_offset = None;
        self.anchor = None;
        self.prepending = false;
        self.send_scroll = Some(SendScroll {
            from: self.last_offset,
            started_at: None,
        });
    }

    pub fn smooth_scroll_active(&self, ui: &Ui<'_>) -> bool {
        self.send_scroll.is_some() && ui.theme().motion > 0.0
    }

    pub fn remaining_scroll(&self, ui: &Ui<'_>, scroll: &Response) -> f32 {
        if !self.smooth_scroll_active(ui) {
            return 0.0;
        }
        ui.scroll_metrics(scroll)
            .map_or(0.0, |(offset, viewport, extent)| {
                ((extent - viewport).max(0.0) - offset).max(0.0)
            })
    }

    pub fn update(
        &mut self,
        ui: &mut Ui<'_>,
        scroll: &Response,
        start: usize,
        exchanges: &[Rect],
    ) -> usize {
        let Some((offset, viewport, extent)) = ui.scroll_metrics(scroll) else {
            return start;
        };
        let viewport_top = ui.scroll_rect(scroll).y;
        let first_layout = self.last_extent.replace(extent).is_none();
        let Some(first) = exchanges.first().filter(|first| first.w > 0.0) else {
            return start;
        };
        let max = (extent - viewport).max(0.0);
        let mut offset = offset.clamp(0.0, max);

        if let Some(before) = self.prepend_extent.take() {
            self.anchor = None;
            self.prepending = false;
            // The scroll metrics on the first pass can still belong to the
            // preview. Keep the anchor through that pass only, even if height is unchanged.
            if first_layout && (extent - before).abs() < 0.5 {
                self.prepend_extent = Some(before);
            }
            let delta = extent - before;
            if self.jump.is_some() {
                offset = (offset + delta).clamp(0.0, max);
                ui.scroll_to_offset(scroll, offset);
            } else if let Some(next) = ui.shift_scroll_offset(scroll, delta) {
                offset = next;
            } else if first_layout {
                ui.request_relayout();
            }
        } else if let Some(saved) = self.restore_offset.take() {
            self.anchor = None;
            self.prepending = false;
            offset = saved.clamp(0.0, max);
            ui.scroll_to_offset(scroll, offset);
        } else if let Some(target) = self.update_send_scroll(ui, scroll, offset, max) {
            self.anchor = None;
            self.prepending = false;
            if (target - offset).abs() > 0.5 {
                ui.scroll_to_offset(scroll, target);
                offset = target;
            }
        } else if let Some(target) = self.update_jump(ui, start, exchanges, offset, max) {
            self.anchor = None;
            self.prepending = false;
            if (target - offset).abs() > 0.5 {
                ui.scroll_to_offset(scroll, target);
                offset = target;
            }
        } else {
            let mut shifted_this_pass = false;
            let reading_up = max > 0.5 && max - offset > BOTTOM_SLACK;
            if reading_up || self.prepending {
                if let Some(anchor) = self.anchor
                    && let Some(pos) = anchor.index.checked_sub(start)
                    && let Some(rect) = exchanges.get(pos)
                    && rect.w > 0.0
                {
                    let cur_top = rect.y - first.y;
                    let delta = cur_top - anchor.top_from_start;
                    if delta.abs() > 0.5 {
                        if let Some(next) = ui.shift_scroll_offset(scroll, delta) {
                            offset = next;
                            shifted_this_pass = true;
                        }
                        self.anchor = Some(Anchor {
                            index: anchor.index,
                            top_from_start: cur_top,
                        });
                    }
                }
                if !shifted_this_pass {
                    self.prepending = false;
                    if max > 0.5 && max - offset > BOTTOM_SLACK {
                        self.anchor = pick_anchor(start, exchanges, viewport_top, viewport);
                    } else {
                        self.anchor = None;
                    }
                }
            } else {
                self.anchor = None;
                self.prepending = false;
            }

            if !shifted_this_pass
                && !self.prepending
                && start > 0
                && offset < LOAD_THRESHOLD
                && (max <= 0.5 || max - offset > BOTTOM_SLACK)
            {
                self.anchor = self
                    .anchor
                    .or_else(|| pick_anchor(start, exchanges, viewport_top, viewport));
                self.count = exchanges.len() + PAGE_SIZE;
                self.prepending = true;
                ui.request_relayout();
            }
        }

        self.last_offset = offset;
        self.reading_offset = (max - offset > BOTTOM_SLACK).then_some(offset);
        let inset = crate::skin::layout().thread_inset;
        let anchor_y = first.y + offset + 80.0 - inset;
        start
            + exchanges
                .iter()
                .rposition(|rect| rect.w > 0.0 && rect.y <= anchor_y)
                .unwrap_or(0)
    }

    fn update_send_scroll(
        &mut self,
        ui: &mut Ui<'_>,
        scroll: &Response,
        _offset: f32,
        max: f32,
    ) -> Option<f32> {
        let ss = self.send_scroll.as_mut()?;
        let duration = crate::chat_ui::send_flight::flight_duration(ui.theme().motion);
        if duration <= 0.0 {
            self.send_scroll = None;
            ui.scroll_to_bottom(scroll);
            return Some(max);
        }
        if ss.started_at.is_some() && (ui.input().scroll != 0.0 || ui.input().pressed) {
            self.send_scroll = None;
            return None;
        }
        let now = ui.elapsed();
        let started = *ss.started_at.get_or_insert(now);
        let u = (now.saturating_sub(started).as_secs_f32() / duration).clamp(0.0, 1.0);
        if u >= 1.0 {
            self.send_scroll = None;
            ui.scroll_to_bottom(scroll);
            return Some(max);
        }
        ui.request_repaint();
        let t = crate::skin_motion::ease(u);
        Some((ss.from + (max - ss.from) * t).clamp(0.0, max))
    }

    fn update_jump(
        &mut self,
        ui: &mut Ui<'_>,
        start: usize,
        exchanges: &[Rect],
        offset: f32,
        max: f32,
    ) -> Option<f32> {
        if ui.input().scroll != 0.0 || ui.input().pressed {
            self.jump = None;
        }
        let jump = self.jump.as_mut()?;
        let rect = exchanges.get(jump.index.checked_sub(start)?)?;
        if rect.w <= 0.0 {
            return Some(offset);
        }
        let to = (rect.y - exchanges.first()?.y).clamp(0.0, max);
        let from = *jump.from.get_or_insert(offset);
        let progress = ui.animate_from(("history-jump", self.jump_id), 0.0, 1.0, 1.0);
        if progress >= 0.999 || (to - from).abs() <= 0.5 {
            self.jump = None;
            return Some(to);
        }
        Some(from + (to - from) * progress)
    }
}

fn pick_anchor(
    start: usize,
    exchanges: &[Rect],
    viewport_top: f32,
    viewport: f32,
) -> Option<Anchor> {
    let first = exchanges.first().filter(|r| r.w > 0.0)?;
    let viewport_bottom = viewport_top + viewport;
    // Prefer the first exchange whose top edge lies inside the visible viewport so height
    // changes in off-screen upper halves of a partially-scrolled exchange are also anchored.
    let pos = exchanges
        .iter()
        .position(|r| {
            r.w > 0.0 && r.h > 0.0 && r.y >= viewport_top - 1.0 && r.y < viewport_bottom
        })
        .or_else(|| {
            exchanges
                .iter()
                .position(|r| r.w > 0.0 && r.h > 0.0 && r.bottom() > viewport_top)
        })
        .or_else(|| exchanges.iter().position(|r| r.w > 0.0 && r.h > 0.0))?;
    Some(Anchor {
        index: start + pos,
        top_from_start: exchanges[pos].y - first.y,
    })
}
