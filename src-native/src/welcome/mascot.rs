use std::{sync::OnceLock, time::Duration};

use cpui::{CursorIcon, Ui};

use super::sprites::{Clip, Frames};
use crate::skin_tokens::{px, token};

pub(super) const LABEL: &str = "和小熊猫栗栗打招呼";

#[derive(Clone, Copy, Default)]
struct Player {
    clip: Clip,
    since: Duration,
    hovered: bool,
}

pub(super) fn timing() -> (Duration, Duration) {
    static TIMING: OnceLock<(Duration, Duration)> = OnceLock::new();
    *TIMING.get_or_init(|| {
        let duration = |key| {
            Duration::from_millis(
                token(key, false)
                    .trim_end_matches("ms")
                    .parse()
                    .expect("mascot duration in ms"),
            )
        };
        (duration("dur-mascot-frame"), duration("dur-mascot-rest"))
    })
}

impl Player {
    fn start(&mut self, clip: Clip, now: Duration) {
        self.clip = clip;
        self.since = now;
    }

    fn sample(&mut self, now: Duration) -> (Clip, usize, Duration) {
        let (step, rest) = timing();
        let elapsed = now.saturating_sub(self.since);
        if self.clip == Clip::Rest {
            if elapsed < rest {
                return (Clip::Rest, 0, rest - elapsed);
            }
            self.start(Clip::Idle, now);
            return (Clip::Idle, 0, step);
        }
        // Use elapsed time, not the number of UI paints. Slow frames can skip poses.
        let index = (elapsed.as_millis() / step.as_millis()) as usize;
        if index >= self.clip.count() {
            self.start(Clip::Rest, now);
            return (Clip::Rest, 0, rest);
        }
        (self.clip, index, step * (index as u32 + 1) - elapsed)
    }

    fn interact(&mut self, now: Duration, hover: bool, click: bool) -> bool {
        let entered = hover && !self.hovered;
        self.hovered = hover;
        if click && self.clip != Clip::Hop {
            self.start(Clip::Hop, now);
        } else if entered && matches!(self.clip, Clip::Rest | Clip::Idle) {
            self.start(Clip::Wave, now);
        } else {
            return false;
        }
        true
    }
}

pub(super) fn show(ui: &mut Ui<'_>, size: f32, visible: bool) {
    let now = ui.elapsed();
    let moving = visible && ui.theme().motion > 0.0;
    let mut player = Player {
        since: now,
        ..Player::default()
    };
    if moving {
        player = ui.local("panda-playback", || player);
    }
    let (clip, index, delay) = player.sample(now);
    let pixels = (size * ui.scale()).round().clamp(1.0, 200.0) as usize;
    let image = ui.local_mut("panda-frames", Frames::default, |f| {
        f.get(clip, index, pixels)
    });
    let Some(image) = image else { return };
    if !moving {
        ui.image(&image)
            .size(size, size)
            .alt("小熊猫栗栗")
            .passive();
        return;
    }
    let (_, hit) = ui
        .row()
        .size(size, size)
        .rounded(px("r-pill"))
        .as_button(LABEL, None)
        .children_with_response(|ui| {
            ui.image(&image).size(size, size).passive();
        });
    if hit.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let started = player.interact(now, hit.hovered(), hit.clicked());
    ui.local_mut("panda-playback", Player::default, |p| *p = player);
    ui.request_repaint_after(if started { timing().0 } else { delay });
}
