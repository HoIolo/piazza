use super::{Arc, Circle, Glyph, Line, PI, Q};

pub const SEARCH: Glyph = Glyph(20.0, &[Circle(9.0, 9.0, 5.5), Line(12.9, 12.9, 16.5, 16.5)]);

pub const PANEL: Glyph = Glyph(
    20.0,
    &[
        Line(6.0, 3.5, 14.0, 3.5),
        Arc(14.0, 6.0, 2.5, -Q, 0.0),
        Line(16.5, 6.0, 16.5, 14.0),
        Arc(14.0, 14.0, 2.5, 0.0, Q),
        Line(14.0, 16.5, 6.0, 16.5),
        Arc(6.0, 14.0, 2.5, Q, PI),
        Line(3.5, 14.0, 3.5, 6.0),
        Arc(6.0, 6.0, 2.5, -PI, -Q),
        Line(7.5, 3.5, 7.5, 16.5),
    ],
);

pub const SETTINGS: Glyph = Glyph(
    18.0,
    &[
        Line(2.5, 5.5, 8.5, 5.5),
        Circle(10.5, 5.5, 2.0),
        Line(12.5, 5.5, 15.5, 5.5),
        Line(2.5, 12.5, 5.5, 12.5),
        Circle(7.5, 12.5, 2.0),
        Line(9.5, 12.5, 15.5, 12.5),
    ],
);

pub const HELP: Glyph = Glyph(
    16.0,
    &[
        Circle(8.0, 8.0, 6.5),
        Arc(8.0, 6.5, 2.0, -PI + 0.24, 1.08),
        Line(8.94, 8.26, 8.0, 8.8),
        Line(8.0, 8.8, 8.0, 9.4),
        Circle(8.0, 11.5, 0.24),
    ],
);

pub const PIN: Glyph = Glyph(
    14.0,
    &[
        Line(7.0, 1.5, 12.5, 7.0),
        Line(7.7, 2.2, 4.6, 5.3),
        Line(11.8, 6.3, 8.7, 9.4),
        Line(4.6, 5.3, 1.7, 5.5),
        Line(8.7, 9.4, 8.5, 12.3),
        Line(1.7, 5.5, 8.5, 12.3),
        Line(5.1, 8.9, 1.5, 12.5),
    ],
);

pub const SPARK: Glyph = Glyph(
    11.5,
    &[
        Arc(0.6, 0.6, 5.15, 0.0, Q),
        Arc(10.9, 0.6, 5.15, Q, PI),
        Arc(10.9, 10.9, 5.15, -PI, -Q),
        Arc(0.6, 10.9, 5.15, -Q, 0.0),
    ],
);

pub const PLUS: Glyph = Glyph(
    16.0,
    &[Line(2.5, 7.5, 12.5, 7.5), Line(7.5, 2.5, 7.5, 12.5)],
);

pub const GROUP_RIGHT: Glyph = Glyph(12.0, &[Line(4.5, 3.0, 7.5, 6.0), Line(7.5, 6.0, 4.5, 9.0)]);

pub const PROMPT: Glyph = Glyph(
    14.0,
    &[
        Circle(7.0, 7.0, 5.5),
        Arc(7.0, 5.6, 1.7, -PI + 0.24, 1.08),
        Line(7.8, 7.1, 7.0, 7.6),
        Line(7.0, 7.6, 7.0, 8.0),
        Circle(7.0, 10.0, 0.24),
    ],
);

pub const RIGHT: Glyph = Glyph(14.0, &[Line(5.5, 3.5, 9.0, 7.0), Line(9.0, 7.0, 5.5, 10.5)]);

pub const DOWN: Glyph = Glyph(14.0, &[Line(3.5, 5.5, 7.0, 9.0), Line(7.0, 9.0, 10.5, 5.5)]);
