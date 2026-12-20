use std::collections::HashMap;

use cpui::Ui;

const INITIAL_PACE_MAX_CHARS: usize = 96;
const STALE_FRAMES: u64 = 180;

pub struct RevealFrame<'a> {
    pub text: &'a str,
    pub mist_chars: f32,
    pub tail_over: f32,
}

#[derive(Clone, Copy)]
struct StreamEntry {
    shown: f32,
    solid: f32,
    vel: f32,
    last_t: f32,
    last_target: usize,
    seen_frame: u64,
}

#[derive(Clone, Copy)]
struct ScrollEntry {
    line_start: usize,
    offset: f32,
    last_t: f32,
    seen_frame: u64,
}

#[derive(Default)]
pub struct StreamReveal {
    frame: u64,
    entries: HashMap<String, StreamEntry>,
    scrolls: HashMap<String, ScrollEntry>,
}

impl StreamReveal {
    pub fn begin_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        if self.frame.is_multiple_of(STALE_FRAMES) {
            let now = self.frame;
            self.entries
                .retain(|_, e| now.wrapping_sub(e.seen_frame) <= STALE_FRAMES);
            self.scrolls
                .retain(|_, s| now.wrapping_sub(s.seen_frame) <= STALE_FRAMES);
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.scrolls.clear();
    }

    /// Advances smooth liquid-velocity pacing and trailing translucent fade for streaming text.
    pub fn advance<'a>(
        &mut self,
        ui: &mut Ui<'_>,
        key: &str,
        source: &'a str,
        streaming: bool,
        compact: bool,
    ) -> RevealFrame<'a> {
        if source.is_empty() || ui.theme().motion <= 0.0 {
            self.entries.remove(key);
            return full_frame(source);
        }
        if !streaming && !self.entries.contains_key(key) {
            return full_frame(source);
        }
        let target_chars = source.chars().count();
        let now = ui.elapsed().as_secs_f32();
        let frame = self.frame;
        let entry = self
            .entries
            .entry(key.to_owned())
            .or_insert_with(|| init_entry(target_chars, now, frame));
        if target_chars < entry.last_target {
            *entry = if streaming {
                init_entry(target_chars, now, frame)
            } else {
                settled_entry(target_chars, now, frame)
            };
        } else {
            let dt = step_dt(now, entry.last_t);
            (entry.last_t, entry.last_target, entry.seen_frame) = (now, target_chars, frame);
            if dt > 0.0 {
                step_entry(entry, target_chars as f32, dt, streaming, compact);
            }
        }
        let target = target_chars as f32;
        if entry.shown >= target - 0.001 && entry.solid >= entry.shown - 0.001 {
            if !streaming {
                self.entries.remove(key);
            }
            return full_frame(source);
        }
        ui.request_repaint();
        let shown_ceil = (entry.shown.ceil() as usize).clamp(1, target_chars);
        let tail_over = (shown_ceil as f32 - entry.shown).clamp(0.0, 0.999);
        let mist_chars =
            (entry.shown - entry.solid).max(if tail_over > 0.001 { 0.5 } else { 0.0 });
        RevealFrame {
            text: prefix_chars(source, shown_ceil),
            mist_chars,
            tail_over,
        }
    }

    /// Smoothly tracks the trailing horizontal scroll offset of a single-line thinking preview.
    pub fn thinking_scroll(
        &mut self,
        ui: &mut Ui<'_>,
        key: &str,
        line_start: usize,
        target: f32,
    ) -> f32 {
        let target = target.max(0.0);
        if ui.theme().motion <= 0.0 {
            self.scrolls.remove(key);
            return target;
        }
        let (now, frame) = (ui.elapsed().as_secs_f32(), self.frame);
        let entry = self.scrolls.entry(key.to_owned()).or_insert(ScrollEntry {
            line_start,
            offset: 0.0,
            last_t: now,
            seen_frame: frame,
        });
        if entry.line_start != line_start {
            (entry.line_start, entry.offset, entry.last_t) = (line_start, 0.0, now);
        } else {
            let dt = step_dt(now, entry.last_t);
            entry.last_t = now;
            if dt > 0.0 {
                entry.offset += (target - entry.offset) * (1.0 - (-dt / 0.075).exp());
                if (target - entry.offset).abs() < 0.35 {
                    entry.offset = target;
                }
            }
        }
        entry.seen_frame = frame;
        if (target - entry.offset).abs() >= 0.35 {
            ui.request_repaint();
        }
        entry.offset
    }
}

fn full_frame(text: &str) -> RevealFrame<'_> {
    RevealFrame {
        text,
        mist_chars: 0.0,
        tail_over: 0.0,
    }
}

fn init_entry(target_chars: usize, last_t: f32, seen_frame: u64) -> StreamEntry {
    if target_chars <= INITIAL_PACE_MAX_CHARS {
        StreamEntry {
            shown: 0.25_f32.min(target_chars as f32),
            solid: 0.0,
            vel: 42.0,
            last_t,
            last_target: target_chars,
            seen_frame,
        }
    } else {
        settled_entry(target_chars, last_t, seen_frame)
    }
}

fn settled_entry(target_chars: usize, last_t: f32, seen_frame: u64) -> StreamEntry {
    let t = target_chars as f32;
    StreamEntry {
        shown: t,
        solid: t,
        vel: 0.0,
        last_t,
        last_target: target_chars,
        seen_frame,
    }
}

fn step_dt(now: f32, last_t: f32) -> f32 {
    let raw = now - last_t;
    if raw <= 0.0 {
        0.0
    } else if raw > 0.08 {
        1.0 / 60.0
    } else {
        raw
    }
}

fn step_entry(entry: &mut StreamEntry, target: f32, dt: f32, streaming: bool, compact: bool) {
    let (show_tau, show_min, max_mist, mist_tau, mist_min) = match (streaming, compact) {
        (false, _) => (0.055, 96.0, 9.0, 0.085, 36.0),
        (true, true) => (0.085, 44.0, 7.0, 0.13, 14.0),
        (true, false) => (0.125, 32.0, 9.5, 0.17, 10.0),
    };
    let backlog = (target - entry.shown).max(0.0);
    if backlog > 0.0 {
        let desired = (backlog / show_tau).clamp(show_min, 520.0);
        if !streaming {
            entry.vel = entry.vel.max(desired);
        } else {
            let blend_tau = if desired > entry.vel { 0.08 } else { 0.16 };
            let k = 1.0 - (-dt / blend_tau).exp();
            entry.vel += (desired - entry.vel) * k;
        }
        entry.shown = (entry.shown + entry.vel.max(show_min) * dt).min(target);
    } else {
        entry.vel *= (-dt / 0.18).exp();
    }
    entry.solid = entry.solid.max(entry.shown - max_mist);
    let lag = (entry.shown - entry.solid).max(0.0);
    if lag > 0.0 {
        entry.solid = (entry.solid + (lag / mist_tau).max(mist_min) * dt).min(entry.shown);
    }
}

fn prefix_chars(text: &str, count: usize) -> &str {
    match text.char_indices().nth(count) {
        Some((byte_idx, _)) => &text[..byte_idx],
        None => text,
    }
}
