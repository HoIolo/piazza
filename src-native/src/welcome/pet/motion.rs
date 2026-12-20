use std::time::Duration;

use super::{Clip, timing};

#[derive(Clone, Copy)]
pub(super) struct Player {
    clip: Clip,
    since: Duration,
    hovered: bool,
    busy: bool,
    draft: usize,
    quiet: u8,
    last_type: Option<Duration>,
}

impl Player {
    pub(super) fn new(now: Duration, busy: bool, draft: usize) -> Self {
        Self {
            clip: if busy { Clip::Watch } else { Clip::Perch },
            since: now,
            hovered: false,
            busy,
            draft,
            quiet: 0,
            last_type: None,
        }
    }

    fn start(&mut self, clip: Clip, now: Duration) {
        self.since = now;
        self.clip = clip;
    }

    pub(super) fn update(&mut self, now: Duration, busy: bool, draft: usize, success: bool) {
        let changed = self.busy != busy;
        let typing = draft != self.draft && draft > 0;
        (self.draft, self.busy) = (draft, busy);
        if changed || typing {
            self.quiet = 0;
        }
        if self.clip == Clip::Love {
            return;
        }
        if changed {
            let clip = match (busy, success) {
                (true, _) => Clip::Watch,
                (_, true) => Clip::Joy,
                _ => Clip::Perch,
            };
            self.start(clip, now);
        } else if typing
            && matches!(self.clip, Clip::Perch | Clip::Blink | Clip::Sleep)
            && self
                .last_type
                .is_none_or(|prev| now.saturating_sub(prev) >= timing().1 / 2)
        {
            self.last_type = Some(now);
            self.start(Clip::Type, now);
        }
    }

    pub(super) fn interact(&mut self, now: Duration, hover: bool, click: bool) -> bool {
        let entered = hover && !self.hovered;
        self.hovered = hover;
        if click && self.clip != Clip::Love {
            self.start(Clip::Love, now);
        } else if entered && matches!(self.clip, Clip::Perch | Clip::Blink | Clip::Sleep) {
            self.start(Clip::Watch, now);
        } else {
            return false;
        }
        self.quiet = 0;
        true
    }

    pub(super) fn sample(&mut self, now: Duration) -> (Clip, usize, Duration) {
        let (step, rest) = timing();
        let mut elapsed = now.saturating_sub(self.since);
        if self.clip == Clip::Perch {
            if elapsed < rest {
                return (Clip::Perch, 0, rest - elapsed);
            }
            self.quiet += 1;
            let next = if self.busy && self.quiet.is_multiple_of(2) {
                Clip::Watch
            } else if !self.busy && !self.hovered && self.quiet == 6 {
                Clip::Sleep
            } else {
                Clip::Blink
            };
            self.quiet %= 6;
            self.start(next, now);
            return (next, 0, step);
        }
        // A nap holds a single frame without continuously waking the window.
        if self.clip == Clip::Sleep {
            let mid = self.clip.count() / 2;
            let hold = step * mid as u32;
            if elapsed >= hold {
                if elapsed < hold + rest {
                    return (Clip::Sleep, mid, hold + rest - elapsed);
                }
                elapsed -= rest;
            }
        }
        let frame = (elapsed.as_millis() / step.as_millis()) as usize;
        if frame >= self.clip.count() {
            self.start(Clip::Perch, now);
            return (Clip::Perch, 0, rest);
        }
        (self.clip, frame, step * (frame as u32 + 1) - elapsed)
    }
}
