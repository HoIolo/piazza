//! Native 16×16 1px-stroke monochrome glyphs for composer command & mention palettes,
//! matching Piazza's sidebar & settings iconography without tinted AI badge clutter.
use std::f32::consts::{FRAC_PI_2 as Q, PI};

use cpui::{
    Color,
    Stroke::{Arc, Circle, Line},
    Ui,
};

use crate::sidebar_icons::{self, Glyph};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuIcon {
    Attach,
    Compose,
    Compress,
    Hive,
    Layers,
    Document,
    Play,
    Usage,
    Activity,
    Shield,
    Book,
    Sliders,
    Server,
    Terminal,
    GitBranch,
    Wrench,
    Eye,
    CheckCircle,
    Clock,
    ListCheck,
    Bolt,
    Package,
    FileImage,
    FileCode,
    FileBraces,
    FilePlain,
}

impl MenuIcon {
    pub fn show(self, ui: &mut Ui<'_>, color: Color) {
        self.glyph().show(ui, color);
    }

    fn glyph(self) -> Glyph {
        match self {
            Self::Attach => PAPERCLIP,
            Self::Compose => sidebar_icons::COMPOSE,
            Self::Compress => COMPRESS,
            Self::Hive => HIVE,
            Self::Layers => sidebar_icons::settings::LAYERS,
            Self::Document => sidebar_icons::settings::DOCUMENT,
            Self::Play => PLAY,
            Self::Usage => sidebar_icons::settings::USAGE,
            Self::Activity => sidebar_icons::ACTIVITY,
            Self::Shield => SHIELD,
            Self::Book => BOOK,
            Self::Sliders => SLIDERS,
            Self::Server => sidebar_icons::settings::SERVER,
            Self::Terminal => TERMINAL,
            Self::GitBranch => GIT_BRANCH,
            Self::Wrench => sidebar_icons::settings::TOOLS,
            Self::Eye => sidebar_icons::actions::EYE,
            Self::CheckCircle => CHECK_CIRCLE,
            Self::Clock => CLOCK,
            Self::ListCheck => LIST_CHECK,
            Self::Bolt => BOLT,
            Self::Package => sidebar_icons::PACKAGE,
            Self::FileImage => FILE_IMAGE,
            Self::FileCode => FILE_CODE,
            Self::FileBraces => FILE_BRACES,
            Self::FilePlain => FILE_PLAIN,
        }
    }
}

const PAPERCLIP: Glyph = Glyph(
    16.0,
    &[
        Line(11.5, 4.5, 11.5, 10.5),
        Arc(8.0, 10.5, 3.5, 0.0, PI),
        Line(4.5, 10.5, 4.5, 4.5),
        Arc(7.0, 4.5, 2.5, -PI, 0.0),
        Line(9.5, 4.5, 9.5, 10.0),
        Arc(8.0, 10.0, 1.5, 0.0, PI),
        Line(6.5, 10.0, 6.5, 5.5),
    ],
);

const COMPRESS: Glyph = Glyph(
    16.0,
    &[
        Line(8.0, 1.5, 8.0, 5.5),
        Line(5.5, 3.0, 8.0, 5.5),
        Line(10.5, 3.0, 8.0, 5.5),
        Line(2.5, 8.0, 13.5, 8.0),
        Line(8.0, 14.5, 8.0, 10.5),
        Line(5.5, 13.0, 8.0, 10.5),
        Line(10.5, 13.0, 8.0, 10.5),
    ],
);

const HIVE: Glyph = Glyph(
    16.0,
    &[
        // Outer hexagon (honeycomb cell)
        Line(8.0, 1.8, 13.4, 4.9),
        Line(13.4, 4.9, 13.4, 11.1),
        Line(13.4, 11.1, 8.0, 14.2),
        Line(8.0, 14.2, 2.6, 11.1),
        Line(2.6, 11.1, 2.6, 4.9),
        Line(2.6, 4.9, 8.0, 1.8),
        // Inner honeycomb spokes meeting the center queen node
        Circle(8.0, 8.0, 1.6),
        Line(8.0, 6.4, 8.0, 1.8),
        Line(9.4, 8.8, 13.4, 11.1),
        Line(6.6, 8.8, 2.6, 11.1),
    ],
);

const TERMINAL: Glyph = Glyph(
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
        Line(4.5, 6.0, 7.0, 8.0),
        Line(7.0, 8.0, 4.5, 10.0),
        Line(8.5, 10.5, 11.5, 10.5),
    ],
);

const PLAY: Glyph = Glyph(
    16.0,
    &[
        Line(5.0, 3.0, 13.0, 8.0),
        Line(13.0, 8.0, 5.0, 13.0),
        Line(5.0, 13.0, 5.0, 3.0),
    ],
);

const SHIELD: Glyph = Glyph(
    16.0,
    &[
        Line(8.0, 2.0, 13.0, 4.0),
        Line(8.0, 2.0, 3.0, 4.0),
        Line(3.0, 4.0, 3.0, 8.0),
        Line(13.0, 4.0, 13.0, 8.0),
        Line(3.0, 8.0, 5.0, 11.5),
        Line(5.0, 11.5, 8.0, 14.0),
        Line(13.0, 8.0, 11.0, 11.5),
        Line(11.0, 11.5, 8.0, 14.0),
        Line(6.0, 8.0, 7.5, 9.5),
        Line(7.5, 9.5, 10.5, 6.5),
    ],
);

const BOOK: Glyph = Glyph(
    16.0,
    &[
        Line(8.0, 5.0, 8.0, 14.0),
        Line(2.0, 3.5, 6.5, 3.5),
        Arc(6.5, 5.0, 1.5, -Q, 0.0),
        Line(14.0, 3.5, 9.5, 3.5),
        Arc(9.5, 5.0, 1.5, -PI, -Q),
        Line(2.0, 3.5, 2.0, 12.5),
        Line(14.0, 3.5, 14.0, 12.5),
        Line(2.0, 12.5, 6.5, 12.5),
        Arc(6.5, 14.0, 1.5, -Q, 0.0),
        Arc(9.5, 14.0, 1.5, -PI, -Q),
        Line(9.5, 12.5, 14.0, 12.5),
    ],
);

const SLIDERS: Glyph = Glyph(
    16.0,
    &[
        Line(2.5, 5.0, 8.0, 5.0),
        Circle(10.0, 5.0, 2.0),
        Line(12.0, 5.0, 13.5, 5.0),
        Line(2.5, 11.0, 4.0, 11.0),
        Circle(6.0, 11.0, 2.0),
        Line(8.0, 11.0, 13.5, 11.0),
    ],
);

const GIT_BRANCH: Glyph = Glyph(
    16.0,
    &[
        Circle(4.5, 4.0, 1.75),
        Circle(4.5, 12.0, 1.75),
        Circle(11.5, 5.5, 1.75),
        Line(4.5, 5.75, 4.5, 10.25),
        Line(11.5, 7.25, 11.5, 9.0),
        Arc(8.5, 9.0, 3.0, 0.0, Q),
        Line(8.5, 12.0, 6.25, 12.0),
    ],
);

const CHECK_CIRCLE: Glyph = Glyph(
    16.0,
    &[
        Circle(8.0, 8.0, 6.0),
        Line(5.5, 8.2, 7.2, 10.0),
        Line(7.2, 10.0, 10.8, 6.2),
    ],
);

const CLOCK: Glyph = Glyph(
    16.0,
    &[
        Circle(8.0, 8.0, 6.0),
        Line(8.0, 4.5, 8.0, 8.0),
        Line(8.0, 8.0, 10.5, 9.5),
    ],
);

const LIST_CHECK: Glyph = Glyph(
    16.0,
    &[
        Line(2.5, 5.0, 4.0, 6.5),
        Line(4.0, 6.5, 6.5, 3.5),
        Line(8.5, 5.5, 13.5, 5.5),
        Line(2.5, 11.0, 4.0, 12.5),
        Line(4.0, 12.5, 6.5, 9.5),
        Line(8.5, 11.5, 13.5, 11.5),
    ],
);

const BOLT: Glyph = Glyph(
    16.0,
    &[
        Line(9.0, 2.0, 4.0, 9.0),
        Line(4.0, 9.0, 8.0, 9.0),
        Line(8.0, 9.0, 7.0, 14.0),
        Line(7.0, 14.0, 12.0, 7.0),
        Line(12.0, 7.0, 8.0, 7.0),
        Line(8.0, 7.0, 9.0, 2.0),
    ],
);

const FILE_CODE: Glyph = Glyph(
    16.0,
    &[
        Line(5.5, 5.0, 2.5, 8.0),
        Line(2.5, 8.0, 5.5, 11.0),
        Line(9.5, 3.5, 6.5, 12.5),
        Line(10.5, 5.0, 13.5, 8.0),
        Line(13.5, 8.0, 10.5, 11.0),
    ],
);

const FILE_BRACES: Glyph = Glyph(
    16.0,
    &[
        Line(6.0, 3.0, 5.0, 3.0),
        Arc(5.0, 4.5, 1.5, -PI, -Q),
        Line(3.5, 4.5, 3.5, 6.5),
        Line(3.5, 6.5, 2.0, 8.0),
        Line(2.0, 8.0, 3.5, 9.5),
        Line(3.5, 9.5, 3.5, 11.5),
        Arc(5.0, 11.5, 1.5, Q, PI),
        Line(5.0, 13.0, 6.0, 13.0),
        Line(10.0, 3.0, 11.0, 3.0),
        Arc(11.0, 4.5, 1.5, -Q, 0.0),
        Line(12.5, 4.5, 12.5, 6.5),
        Line(12.5, 6.5, 14.0, 8.0),
        Line(14.0, 8.0, 12.5, 9.5),
        Line(12.5, 9.5, 12.5, 11.5),
        Arc(11.0, 11.5, 1.5, 0.0, Q),
        Line(11.0, 13.0, 10.0, 13.0),
    ],
);

const FILE_IMAGE: Glyph = Glyph(
    16.0,
    &[
        Line(4.5, 2.5, 11.5, 2.5),
        Arc(11.5, 4.5, 2.0, -Q, 0.0),
        Line(13.5, 4.5, 13.5, 11.5),
        Arc(11.5, 11.5, 2.0, 0.0, Q),
        Line(11.5, 13.5, 4.5, 13.5),
        Arc(4.5, 11.5, 2.0, Q, PI),
        Line(2.5, 11.5, 2.5, 4.5),
        Arc(4.5, 4.5, 2.0, -PI, -Q),
        Circle(6.0, 6.0, 1.0),
        Line(3.2, 12.2, 7.2, 8.5),
        Line(7.2, 8.5, 9.5, 10.5),
        Line(8.8, 9.8, 10.6, 8.0),
        Line(10.6, 8.0, 13.0, 11.2),
    ],
);

const FILE_PLAIN: Glyph = Glyph(
    16.0,
    &[
        Line(4.5, 1.5, 9.5, 1.5),
        Line(9.5, 1.5, 13.5, 5.5),
        Line(9.5, 1.5, 9.5, 4.5),
        Arc(10.5, 4.5, 1.0, Q, PI),
        Line(10.5, 5.5, 13.5, 5.5),
        Line(13.5, 5.5, 13.5, 12.5),
        Arc(11.5, 12.5, 2.0, 0.0, Q),
        Line(11.5, 14.5, 4.5, 14.5),
        Arc(4.5, 12.5, 2.0, Q, PI),
        Line(2.5, 12.5, 2.5, 3.5),
        Arc(4.5, 3.5, 2.0, -PI, -Q),
    ],
);
