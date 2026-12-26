//! Original Piazza 16×16 Pixel Bee sprites (Queen & Worker) with low-FPS stepped frame
//! animations, 16-color worker identity palette, dark-theme halo, and 5×5 status corner badges.
use std::time::Duration;

use cpui::{Color, Rect, Stroke, Ui};

use super::model::{MemberStatus, QueenStatus, SwarmPhase};
use crate::skin;

pub const QUEEN_GOLD: u32 = 0xDDA53B;
pub const RETIRED_GRAY: u32 = 0x8C919B;

/// 16 softened Morandi / Linear-balanced worker identity hues (calm, harmonious, never neon).
pub const PALETTE: [u32; 16] = [
    0x5B8DEF, // calm slate blue
    0x3DA67A, // sage emerald
    0xD98A4A, // warm ochre
    0x8B7AE8, // muted iris
    0xD46B8E, // dusty rose
    0x3B9FB0, // muted teal
    0xC9A03C, // muted mustard
    0x6F7ED8, // periwinkle
    0x4B9E8E, // seafoam
    0xCF6561, // muted coral
    0x7FA84F, // olive leaf
    0xA277C7, // soft lavender
    0x4E96C9, // steel sky
    0xC47F45, // terracotta
    0x55A670, // soft mint
    0xC76478, // muted berry
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeeMood {
    Working,
    Waiting,
    Idle,
    Queued,
    Blocked,
    Retired,
    Paused,
}

impl BeeMood {
    pub fn from_worker(status: MemberStatus, phase: SwarmPhase) -> Self {
        if status == MemberStatus::Retired {
            return Self::Retired;
        }
        if phase == SwarmPhase::Paused {
            return Self::Paused;
        }
        match status {
            MemberStatus::Working => Self::Working,
            MemberStatus::Waiting => Self::Waiting,
            MemberStatus::Idle => Self::Idle,
            MemberStatus::Queued => Self::Queued,
            MemberStatus::Blocked => Self::Blocked,
            MemberStatus::Retired => Self::Retired,
        }
    }

    pub fn from_queen(status: QueenStatus, phase: SwarmPhase) -> Self {
        if phase == SwarmPhase::Paused {
            return Self::Paused;
        }
        match status {
            QueenStatus::Thinking => Self::Working,
            QueenStatus::Standby => Self::Idle,
            QueenStatus::Paused => Self::Paused,
        }
    }
}

pub fn worker_color(color_index: usize) -> Color {
    Color::hex(PALETTE[color_index % PALETTE.len()])
}

pub fn queen_color() -> Color {
    Color::hex(QUEEN_GOLD)
}

/// Crisp 1px-stroke monochrome Hive Hexagon glyph matching Piazza's native iconography.
pub fn render_hive_glyph(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 16.0;
        let w = (1.2 * s).max(1.0);
        let shapes = [
            Stroke::Line(8.0 * s, 1.8 * s, 13.4 * s, 4.9 * s),
            Stroke::Line(13.4 * s, 4.9 * s, 13.4 * s, 11.1 * s),
            Stroke::Line(13.4 * s, 11.1 * s, 8.0 * s, 14.2 * s),
            Stroke::Line(8.0 * s, 14.2 * s, 2.6 * s, 11.1 * s),
            Stroke::Line(2.6 * s, 11.1 * s, 2.6 * s, 4.9 * s),
            Stroke::Line(2.6 * s, 4.9 * s, 8.0 * s, 1.8 * s),
            Stroke::Circle(8.0 * s, 8.0 * s, 1.55 * s),
            Stroke::Line(8.0 * s, 6.45 * s, 8.0 * s, 1.8 * s),
            Stroke::Line(9.35 * s, 8.8 * s, 13.4 * s, 11.1 * s),
            Stroke::Line(6.65 * s, 8.8 * s, 2.6 * s, 11.1 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}

// 16×16 pixel sprites:
// '.' transparent, 'O' dark outline, 'B' identity body, 'H' bright highlight,
// 'S' dark stripe, 'W' wing fill, 'w' wing shade, 'E' eye shine, 'C' golden crown
const WORKER_A: [&str; 16] = [
    "................",
    "......OO..OO....",
    "..O..OWWOOwWO...",
    "...O.OWWWWWWWO..",
    "....O.OwwwwOO...",
    "...OOOOOOOOOO...",
    "..OBHBBBSBBBSO..",
    ".OBOBBBBSBBBSBO.",
    ".OBEBBBBSBBBSBOO",
    ".OBBBBBBSBBBSBO.",
    "..OBBBBBSBBBSO..",
    "...OOOOOOOOOO...",
    "....O..O...O....",
    "................",
    "................",
    "................",
];

const WORKER_B: [&str; 16] = [
    "................",
    "................",
    "..O.............",
    "...O..OOOOOO....",
    "....OOWWWWWwO...",
    "...OOOOOOOOOO...",
    "..OBHBBBSBBBSO..",
    ".OBOBBBBSBBBSBO.",
    ".OBEBBBBSBBBSBOO",
    ".OBBBBBBSBBBSBO.",
    "..OBBBBBSBBBSO..",
    "...OOOOOOOOOO...",
    "....O..O...O....",
    "................",
    "................",
    "................",
];

const QUEEN_A: [&str; 16] = [
    "..C.C.C.........",
    "..CCCCC..OO.OO..",
    "..OCOCO.OWWOwWO.",
    "...OOO..OWWWWWWO",
    "....O...OwwwwOO.",
    "...OOOOOOOOOO...",
    "..OBHBBBSBBBSO..",
    ".OBOBBBBSBBBSBO.",
    ".OBEBBBBSBBBSBOO",
    ".OBBBBBBSBBBSBO.",
    "..OBBBBBSBBBSO..",
    "...OOOOOOOOOO...",
    "....O..O...O....",
    "................",
    "................",
    "................",
];

const QUEEN_B: [&str; 16] = [
    "................",
    "..C.C.C.........",
    "..CCCCC.........",
    "..OCOCO.OOOOOO..",
    "...OOO.OWWWWWwO.",
    "...OOOOOOOOOO...",
    "..OBHBBBSBBBSO..",
    ".OBOBBBBSBBBSBO.",
    ".OBEBBBBSBBBSBOO",
    ".OBBBBBBSBBBSBO.",
    "..OBBBBBSBBBSO..",
    "...OOOOOOOOOO...",
    "....O..O...O....",
    "................",
    "................",
    "................",
];

const BADGE_IDLE: [&str; 5] = ["OOOOO", "...O.", "..O..", ".O...", "OOOOO"];
const BADGE_BLOCKED: [&str; 5] = ["..O..", "..O..", "..O..", ".....", "..O.."];
const BADGE_PAUSED: [&str; 5] = [".O.O.", ".O.O.", ".O.O.", ".O.O.", ".O.O."];
const BADGE_WAIT_A: [&str; 5] = ["OOOOO", ".OOO.", "..O..", ".O.O.", "OOOOO"];
const BADGE_WAIT_B: [&str; 5] = ["OOOOO", ".O.O.", "..O..", ".OOO.", "OOOOO"];

/// Renders an animated or static 16×16 Pixel Bee on a passive CPUI canvas.
/// Automatically downgrades gracefully when `reduced_motion()` (`theme.motion == 0.0`).
pub fn render_opts(
    ui: &mut Ui<'_>,
    is_queen: bool,
    color: Color,
    mood: BeeMood,
    size: f32,
    animated: bool,
    show_badge: bool,
) {
    let dark = ui.theme().is_dark();
    let motion = animated && ui.theme().motion > 0.0;
    let ms = ui.elapsed().as_millis() as u64;
    let period = if is_queen { 420 } else { 220 };

    let (wing_b, bob_y, badge_blink) = match mood {
        BeeMood::Working if motion => {
            ui.request_repaint_after(Duration::from_millis(if is_queen { 210 } else { 110 }));
            let phase = (ms / period) % 2;
            (phase == 1, if phase == 0 { -1.2 } else { 0.8 }, true)
        }
        BeeMood::Waiting if motion => {
            ui.request_repaint_after(Duration::from_millis(300));
            (false, 0.0, (ms / 600).is_multiple_of(2))
        }
        BeeMood::Blocked if motion => {
            ui.request_repaint_after(Duration::from_millis(280));
            (false, 0.0, (ms / 550).is_multiple_of(2))
        }
        BeeMood::Idle | BeeMood::Paused => (true, 0.0, true),
        BeeMood::Working | BeeMood::Waiting | BeeMood::Queued | BeeMood::Blocked | BeeMood::Retired => {
            (false, 0.0, true)
        }
    };

    let alpha = match mood {
        BeeMood::Queued => 0.48,
        BeeMood::Retired => 0.85,
        _ => 1.0,
    };
    let body = if mood == BeeMood::Retired {
        Color::hex(RETIRED_GRAY)
    } else {
        color
    };
    let highlight = body.mix(Color::hex(0xFFFFFF), 0.34);
    let stripe = Color::hex(if dark { 0x342E38 } else { 0x4B434B }).alpha(alpha);
    let outline = Color::hex(if dark { 0x2A262E } else { 0x403940 }).alpha(alpha);
    let wing = if dark {
        Color::hex(0xE8F2FF).alpha(0.88 * alpha)
    } else {
        Color::hex(0xE5F0FF).alpha(0.96 * alpha)
    };
    let wing_shade = if dark {
        Color::hex(0xBCD6F8).alpha(0.82 * alpha)
    } else {
        Color::hex(0xC6DCFA).alpha(0.92 * alpha)
    };
    let eye = Color::hex(0xFFFFFF).alpha(alpha);
    let crown = Color::hex(0xE8B84B).alpha(alpha);
    let halo = Color::hex(0xFFFFFF).alpha(0.12 * alpha);
    let sprite = match (is_queen, wing_b) {
        (true, false) => &QUEEN_A,
        (true, true) => &QUEEN_B,
        (false, false) => &WORKER_A,
        (false, true) => &WORKER_B,
    };
    let colors = skin::palette(dark);

    ui.canvas(size, size).passive().paint(move |p| {
        let cell = size / 16.0;
        // On dark surfaces, paint a gentle 1-cell halo only around the main body/wing silhouette.
        if dark {
            for (r, row) in sprite.iter().enumerate() {
                if !(5..=12).contains(&r) {
                    continue;
                }
                for (c, ch) in row.bytes().enumerate() {
                    if ch != b'O' {
                        continue;
                    }
                    for (dr, dc) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
                        let nr = r as isize + dr;
                        let nc = c as isize + dc;
                        if (0..16).contains(&nr) && (0..16).contains(&nc) {
                            if sprite[nr as usize].as_bytes()[nc as usize] == b'.' {
                                p.rect(
                                    Rect::new(
                                        nc as f32 * cell,
                                        nr as f32 * cell + bob_y,
                                        cell.ceil(),
                                        cell.ceil(),
                                    ),
                                    halo,
                                );
                            }
                        }
                    }
                }
            }
        }
        for (r, row) in sprite.iter().enumerate() {
            for (c, ch) in row.bytes().enumerate() {
                let fill = match ch {
                    b'O' => outline,
                    b'B' => body.alpha(alpha),
                    b'H' => highlight.alpha(alpha),
                    b'S' => stripe,
                    b'W' => wing,
                    b'w' => wing_shade,
                    b'E' => eye,
                    b'C' => crown,
                    _ => continue,
                };
                p.rect(
                    Rect::new(
                        c as f32 * cell,
                        r as f32 * cell + bob_y,
                        cell.ceil(),
                        cell.ceil(),
                    ),
                    fill,
                );
            }
        }
        if show_badge {
            let badge: Option<(&[&str; 5], Color)> = match mood {
                BeeMood::Idle => Some((&BADGE_IDLE, colors.tertiary)),
                BeeMood::Blocked if badge_blink => Some((&BADGE_BLOCKED, colors.diff_del)),
                BeeMood::Paused => Some((&BADGE_PAUSED, colors.secondary)),
                BeeMood::Waiting => Some((
                    if badge_blink { &BADGE_WAIT_A } else { &BADGE_WAIT_B },
                    colors.secondary,
                )),
                _ => None,
            };
            if let Some((grid, bcol)) = badge {
                let bcell = (size * 0.068).max(1.2);
                let bx0 = size - bcell * 5.0 - 1.0;
                let by0 = 1.0;
                let bg_pill = colors.canvas.alpha(0.88);
                p.rounded(
                    Rect::new(bx0 - 1.5, by0 - 1.5, bcell * 5.0 + 3.0, bcell * 5.0 + 3.0),
                    2.5,
                    bg_pill,
                );
                for (r, row) in grid.iter().enumerate() {
                    for (c, ch) in row.bytes().enumerate() {
                        if ch == b'O' {
                            p.rect(
                                Rect::new(
                                    bx0 + c as f32 * bcell,
                                    by0 + r as f32 * bcell,
                                    bcell.ceil(),
                                    bcell.ceil(),
                                ),
                                bcol,
                            );
                        }
                    }
                }
            }
        }
    });
}
