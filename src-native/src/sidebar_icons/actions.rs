//! Compact glyphs for form fields and row actions.
use super::{Arc, Circle, Glyph, Line, PI, Q};
pub use super::{COMPOSE as EDIT, DOWN, OPEN_FOLDER, PLUS};

pub const UP: Glyph = Glyph(14.0, &[Line(3.5, 8.5, 7.0, 5.0), Line(7.0, 5.0, 10.5, 8.5)]);
pub const CHECK: Glyph = Glyph(
    14.0,
    &[Line(2.5, 7.5, 5.5, 10.5), Line(5.5, 10.5, 11.5, 4.0)],
);
pub const SEARCH: Glyph = Glyph(14.0, &[Circle(6.0, 6.0, 4.5), Line(9.2, 9.2, 12.5, 12.5)]);
pub const CLOSE: Glyph = Glyph(
    14.0,
    &[Line(3.5, 3.5, 10.5, 10.5), Line(10.5, 3.5, 3.5, 10.5)],
);

pub const USER: Glyph = Glyph(
    16.0,
    &[
        Circle(8.0, 5.0, 3.0),
        Arc(6.0, 14.0, 3.5, -PI, -Q),
        Line(6.0, 10.5, 10.0, 10.5),
        Arc(10.0, 14.0, 3.5, -Q, 0.0),
    ],
);

pub const KEY: Glyph = Glyph(
    16.0,
    &[
        Arc(10.5, 5.5, 4.0, 2.85, 2.0 * PI + 1.86),
        Circle(11.5, 4.5, 0.55),
        Line(6.67, 6.65, 1.5, 11.82),
        Line(1.5, 11.82, 1.5, 14.5),
        Line(1.5, 14.5, 4.5, 14.5),
        Line(4.5, 14.5, 4.5, 12.5),
        Line(4.5, 12.5, 6.25, 12.5),
        Line(6.25, 12.5, 9.35, 9.35),
    ],
);

pub const TRASH: Glyph = Glyph(
    16.0,
    &[
        Line(2.0, 4.5, 14.0, 4.5),
        Arc(7.0, 3.0, 1.5, -PI, -Q),
        Line(7.0, 1.5, 9.0, 1.5),
        Arc(9.0, 3.0, 1.5, -Q, 0.0),
        Line(3.5, 4.5, 3.5, 12.5),
        Arc(5.5, 12.5, 2.0, Q, PI),
        Line(5.5, 14.5, 10.5, 14.5),
        Arc(10.5, 12.5, 2.0, 0.0, Q),
        Line(12.5, 4.5, 12.5, 12.5),
        Line(6.5, 7.5, 6.5, 11.5),
        Line(9.5, 7.5, 9.5, 11.5),
    ],
);

pub const COPY: Glyph = Glyph(
    16.0,
    &[
        Line(6.5, 5.5, 12.5, 5.5),
        Arc(12.5, 7.5, 2.0, -Q, 0.0),
        Line(14.5, 7.5, 14.5, 12.5),
        Arc(12.5, 12.5, 2.0, 0.0, Q),
        Line(12.5, 14.5, 6.5, 14.5),
        Arc(6.5, 12.5, 2.0, Q, PI),
        Line(4.5, 12.5, 4.5, 7.5),
        Arc(6.5, 7.5, 2.0, -PI, -Q),
        Line(1.5, 10.0, 1.5, 3.5),
        Arc(3.5, 3.5, 2.0, -PI, -Q),
        Line(3.5, 1.5, 10.0, 1.5),
    ],
);

pub const DOWNLOAD: Glyph = Glyph(
    16.0,
    &[
        Line(7.5, 1.5, 7.5, 10.5),
        Line(4.0, 7.0, 7.5, 10.5),
        Line(7.5, 10.5, 11.0, 7.0),
        Line(1.5, 10.5, 1.5, 12.0),
        Arc(3.0, 12.0, 1.5, Q, PI),
        Line(3.0, 13.5, 12.0, 13.5),
        Arc(12.0, 12.0, 1.5, 0.0, Q),
        Line(13.5, 12.0, 13.5, 10.5),
    ],
);

pub const UNDO: Glyph = Glyph(
    16.0,
    &[
        Line(5.5, 1.5, 2.0, 5.0),
        Line(2.0, 5.0, 5.5, 8.5),
        Line(2.5, 5.5, 9.5, 5.5),
        Arc(9.5, 9.5, 4.0, -Q, Q),
        Line(9.5, 13.5, 5.5, 13.5),
    ],
);

pub const EYE: Glyph = Glyph(
    16.0,
    &[
        Arc(8.0, 11.5, 7.5, -2.66, -0.48),
        Arc(8.0, 4.5, 7.5, 0.48, 2.66),
        Circle(8.0, 8.0, 2.0),
    ],
);

pub const EYE_OFF: Glyph = Glyph(
    16.0,
    &[
        Arc(8.0, 11.5, 7.5, -2.66, -2.18),
        Arc(8.0, 11.5, 7.5, -1.65, -0.48),
        Arc(8.0, 4.5, 7.5, 0.48, 0.96),
        Arc(8.0, 4.5, 7.5, 1.49, 2.66),
        Line(2.0, 2.0, 14.0, 14.0),
    ],
);
