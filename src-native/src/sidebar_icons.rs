//! Sidebar glyphs are drawn at their layout size. Half-pixel centers keep thin edges
//! sharp at 100%, and CPUI rasterizes the same outlines at the screen scale.
use cpui::{
    Color, Stroke,
    Stroke::{Arc, Circle, Line},
    Ui,
};
use std::f32::consts::{FRAC_PI_2 as Q, PI};

pub mod actions;
mod controls;
pub mod settings;
pub use controls::*;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy)]
pub struct Glyph(pub(crate) f32, pub(crate) &'static [Stroke]);

impl Glyph {
    pub fn show(self, ui: &mut Ui<'_>, color: Color) {
        ui.canvas(self.0, self.0).passive().paint(move |p| {
            p.strokes(self.1, 1.0, color.alpha(color.a * 0.88));
        });
    }
}

pub const COMPOSE: Glyph = Glyph(
    16.0,
    &[
        Line(7.5, 2.5, 4.5, 2.5),
        Arc(4.5, 4.5, 2.0, -PI, -Q),
        Line(2.5, 4.5, 2.5, 11.5),
        Arc(4.5, 11.5, 2.0, Q, PI),
        Line(4.5, 13.5, 11.5, 13.5),
        Arc(11.5, 11.5, 2.0, 0.0, Q),
        Line(13.5, 11.5, 13.5, 8.5),
        Line(6.0, 10.0, 6.6, 7.6),
        Line(6.6, 7.6, 12.0, 2.2),
        Arc(12.9, 3.1, 1.27, -1.5 * Q, 0.5 * Q),
        Line(13.8, 4.0, 8.4, 9.4),
        Line(8.4, 9.4, 6.0, 10.0),
    ],
);

#[allow(dead_code)]
pub const BOARD: Glyph = Glyph(
    16.0,
    &[
        Line(3.5, 2.5, 12.5, 2.5),
        Arc(12.5, 4.5, 2.0, -Q, 0.0),
        Line(14.5, 4.5, 14.5, 11.5),
        Arc(12.5, 11.5, 2.0, 0.0, Q),
        Line(12.5, 13.5, 3.5, 13.5),
        Arc(3.5, 11.5, 2.0, Q, PI),
        Line(1.5, 11.5, 1.5, 4.5),
        Arc(3.5, 4.5, 2.0, -PI, -Q),
        Line(4.5, 5.5, 4.5, 8.5),
        Line(8.0, 5.5, 8.0, 10.5),
        Line(11.5, 5.5, 11.5, 7.0),
    ],
);

pub const PACKAGE: Glyph = Glyph(
    16.0,
    &[
        Line(8.0, 1.5, 13.5, 4.5),
        Line(13.5, 4.5, 13.5, 11.5),
        Line(13.5, 11.5, 8.0, 14.5),
        Line(8.0, 14.5, 2.5, 11.5),
        Line(2.5, 11.5, 2.5, 4.5),
        Line(2.5, 4.5, 8.0, 1.5),
        Line(2.5, 4.5, 8.0, 7.5),
        Line(8.0, 7.5, 13.5, 4.5),
        Line(8.0, 7.5, 8.0, 14.5),
    ],
);

pub const INBOX: Glyph = Glyph(
    16.0,
    &[
        Line(1.5, 8.5, 4.0, 3.0),
        Line(4.0, 3.0, 12.0, 3.0),
        Line(12.0, 3.0, 14.5, 8.5),
        Line(1.5, 8.5, 1.5, 12.0),
        Arc(3.0, 12.0, 1.5, Q, PI),
        Line(3.0, 13.5, 13.0, 13.5),
        Arc(13.0, 12.0, 1.5, 0.0, Q),
        Line(14.5, 12.0, 14.5, 8.5),
        Line(1.5, 8.5, 5.5, 8.5),
        Arc(8.0, 8.5, 2.5, 0.0, PI),
        Line(10.5, 8.5, 14.5, 8.5),
    ],
);

pub const ACTIVITY: Glyph = Glyph(
    16.0,
    &[
        Line(1.0, 8.5, 4.0, 8.5),
        Line(4.0, 8.5, 6.25, 2.0),
        Line(6.25, 2.0, 9.75, 14.0),
        Line(9.75, 14.0, 12.0, 8.5),
        Line(12.0, 8.5, 15.0, 8.5),
    ],
);

pub const FOLDER: Glyph = Glyph(
    16.0,
    &[
        Line(1.5, 4.0, 1.5, 12.0),
        Arc(3.0, 4.0, 1.5, -PI, -Q),
        Line(3.0, 2.5, 6.0, 2.5),
        Line(6.0, 2.5, 8.0, 4.5),
        Line(8.0, 4.5, 13.0, 4.5),
        Arc(13.0, 6.0, 1.5, -Q, 0.0),
        Line(14.5, 6.0, 14.5, 12.0),
        Arc(13.0, 12.0, 1.5, 0.0, Q),
        Line(13.0, 13.5, 3.0, 13.5),
        Arc(3.0, 12.0, 1.5, Q, PI),
    ],
);

pub const OPEN_FOLDER: Glyph = Glyph(
    16.0,
    &[
        Line(1.5, 4.0, 1.5, 12.0),
        Arc(3.0, 4.0, 1.5, -PI, -Q),
        Line(3.0, 2.5, 6.0, 2.5),
        Line(6.0, 2.5, 8.0, 4.5),
        Line(8.0, 4.5, 12.0, 4.5),
        Arc(12.0, 6.0, 1.5, -Q, 0.0),
        Line(13.5, 6.0, 13.5, 7.5),
        Line(4.5, 7.5, 14.0, 7.5),
        Arc(14.0, 8.5, 1.0, -Q, 0.30),
        Line(14.95, 8.8, 13.8, 12.45),
        Arc(12.37, 12.0, 1.5, 0.30, Q),
        Line(12.37, 13.5, 3.0, 13.5),
        Arc(3.0, 12.0, 1.5, Q, PI),
        Line(2.0, 13.0, 3.55, 8.2),
        Arc(4.5, 8.5, 1.0, -PI + 0.30, -Q),
    ],
);
