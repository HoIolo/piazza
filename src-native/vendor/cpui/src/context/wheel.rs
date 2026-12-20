//! Smooth discrete wheel notches only. Pixel deltas and drag input are already paced.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, Offscreen, Theme, Ui};
    use std::time::{Duration, Instant};

    #[derive(Default)]
    struct Pane(f32);

    impl App for Pane {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let (_, scroll) = ui.scroll().w(300.).h(180.).children_with_response(|ui| {
                ui.column().w_fill().h(900.);
            });
            self.0 = ui.scroll_metrics(&scroll).map_or(0., |m| m.0);
        }
    }

    #[test]
    fn wheel_tracks_display_ticks_reverses_and_stops_on_press() {
        let mut ctx = Context::new(Theme {
            motion: 0.18,
            ..Theme::light()
        });
        let mut target = Offscreen::new(300., 180., 1.).unwrap();
        let mut pane = Pane::default();
        let start = Instant::now();
        let mut frame = |ctx: &mut Context, i: u64, delta: f32| {
            ctx.input.time = Some(start + Duration::from_millis(i * 7));
            ctx.input.pointer = Some((75., 70.));
            ctx.wheel_lines = delta != 0.;
            ctx.input.scroll = delta;
            ctx.frame(&mut target, &mut pane);
            pane.0
        };
        frame(&mut ctx, 0, 0.);
        let first = frame(&mut ctx, 1, 120.);
        assert!(first > 0. && first < 120.);
        assert!(frame(&mut ctx, 2, 120.) > first);
        for i in 3..22 {
            frame(&mut ctx, i, 0.);
        }
        assert_eq!(frame(&mut ctx, 22, 0.), 240.);
        let up = frame(&mut ctx, 23, -120.);
        assert!(up < 240.);
        let down = frame(&mut ctx, 24, 120.);
        assert!(down > up);
        ctx.input.pressed = true;
        assert_eq!(frame(&mut ctx, 25, 0.), down);
        assert_eq!(frame(&mut ctx, 26, 0.), down);
        ctx.theme.motion = 0.;
        assert_eq!(frame(&mut ctx, 27, -40.), down - 40.);
    }
}
use super::Context;
use crate::id::Id;

pub(super) struct Wheel {
    pub(super) id: Id,
    distance: f32,
    remaining: f32,
}

impl Context {
    pub(crate) fn cancel_wheel(&mut self, id: Id) {
        if self.wheel.as_ref().is_some_and(|w| w.id == id) {
            self.wheel = None;
        }
    }

    pub(super) fn queue_wheel(&mut self, id: Id, delta: f32, offset: f32, max: f32) {
        let carry = self
            .wheel
            .take()
            .filter(|w| w.id == id && w.distance.signum() == delta.signum())
            .map_or(0.0, |w| w.distance);
        let distance = (offset + carry + delta).clamp(0.0, max) - offset;
        self.wheel = Some(Wheel {
            id,
            distance,
            remaining: self.theme.motion * (2.0 / 3.0),
        });
    }

    pub(super) fn advance_wheel(&mut self) {
        let Some(mut wheel) = self.wheel.take() else {
            return;
        };
        let Some(state) = self.scroll.get_mut(&wheel.id) else {
            return;
        };
        let max = (state.extent - state.viewport).max(0.0);
        let target = (state.offset + wheel.distance).clamp(0.0, max);
        let before = wheel.remaining;
        wheel.remaining = (before - self.dt).max(0.0);
        // Quadratic ease-out, evaluated as the fraction of outstanding travel.
        let left = if before > 0.0 && self.theme.motion > 0.0 {
            (wheel.remaining / before).powi(2)
        } else {
            0.0
        };
        wheel.distance = (target - state.offset) * left;
        if target < state.offset {
            state.stick = false;
        }
        if wheel.distance.abs() < 0.5 {
            state.offset = target;
        } else {
            state.offset = target - wheel.distance;
            self.wheel = Some(wheel);
            self.repaint = true;
        }
    }
}
