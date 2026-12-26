use std::{collections::HashMap, time::Instant};

use cpui::{Font, TextFade, Ui};

use crate::skin;

const HOVER_DELAY_S: f32 = 0.16;
const SPEED_PX_PER_SEC: f32 = 28.0;
const RETURN_DUR_S: f32 = 0.18;
const FADE_W: f32 = 16.0;

#[derive(Default)]
pub struct MarqueeState {
    key: Option<String>,
    since: Option<Instant>,
    last_frame: Option<Instant>,
    offsets: HashMap<String, f32>,
}

impl MarqueeState {
    pub fn tick(&mut self, hovered: Option<&str>) {
        let now = Instant::now();
        self.last_frame = Some(now);
        if hovered != self.key.as_deref() {
            self.key = hovered.map(str::to_owned);
            self.since = self.key.as_ref().map(|_| now);
        }
    }

    #[cfg(test)]
    pub fn max_offset(&self) -> f32 {
        self.offsets.values().copied().fold(0.0, f32::max)
    }

    fn dt(&self, now: Instant) -> f32 {
        self.last_frame
            .map_or(1.0 / 60.0, |p| {
                now.saturating_duration_since(p).as_secs_f32()
            })
            .clamp(0.0, 0.05)
    }

    fn hover_elapsed(&self, key: &str, hovered: bool, now: Instant) -> f32 {
        if !hovered || self.key.as_deref() != Some(key) {
            return 0.0;
        }
        self.since
            .map_or(0.0, |s| now.saturating_duration_since(s).as_secs_f32())
    }
}

/// Exact React SessionTitle: no ellipsis, true per-glyph alpha edge fade (seamless over frosted
/// glass and hover highlights), plus smooth hover marquee for overflowing titles.
pub fn session_title(
    marquee: &mut MarqueeState,
    ui: &mut Ui<'_>,
    key: &str,
    title: &str,
    hovered: bool,
) {
    let fg = skin::palette(ui.theme().is_dark()).sidebar_text;
    let now = Instant::now();
    let dt = marquee.dt(now);
    let hover_elapsed = marquee.hover_elapsed(key, hovered, now);
    let mut offset = marquee.offsets.get(key).copied().unwrap_or(0.0);
    let (mut repaint, mut new_offset) = (false, offset);
    let text_w = ui.text_width(Font::ui(14.0), title);

    ui.key(("title-clip", key), |ui| {
        ui.row()
            .fill()
            .min_w(0.0)
            .h(20.0)
            .overflow_hidden()
            .items_center()
            .children(|ui| {
                let clip_w = ui.available_width();
                let overflow = if clip_w > 1.0 {
                    (text_w - clip_w).max(0.0)
                } else {
                    0.0
                };
                if hovered && overflow > 0.5 {
                    if hover_elapsed < HOVER_DELAY_S {
                        repaint = true;
                    } else {
                        offset = (offset + SPEED_PX_PER_SEC * dt).min(overflow);
                        repaint = offset < overflow;
                    }
                } else if offset > 0.0 {
                    let speed = (overflow / RETURN_DUR_S).max(160.0);
                    offset = (offset - speed * dt).max(0.0);
                    repaint = offset > 0.0;
                }
                new_offset = offset;
                let max_fade = FADE_W.min(clip_w * 0.5);
                let left_fade = if offset > 0.5 {
                    offset.min(max_fade)
                } else {
                    0.0
                };
                let remaining = (overflow - offset).max(0.0);
                let right_fade = if remaining > 0.5 {
                    max_fade.min(remaining + 6.0)
                } else {
                    0.0
                };
                ui.row().offset(-offset, 0.0).children(|ui| {
                    let el = ui.text(title).text_size(14.0).text_color(fg).no_shrink();
                    if left_fade > 0.5 || right_fade > 0.5 {
                        el.text_fade(TextFade::edges(left_fade, right_fade));
                    }
                });
            });
    });

    if new_offset > 0.0 {
        marquee.offsets.insert(key.to_owned(), new_offset);
    } else {
        marquee.offsets.remove(key);
    }
    if repaint {
        ui.request_repaint();
    }
}
