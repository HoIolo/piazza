//! What a layout node draws, and recorded canvas commands.

use std::ops::Range;

use cpui_render::{Color, Font, Rect};

use crate::style::Align;
use crate::ui::Bitmap;
use crate::ui::IconName;

/// Streaming text and clip-edge fade parameters of a `Content::Text` node.
///
/// Characters at index `<= solid` render at full opacity, characters in `solid..tip` dissolve
/// smoothly into a translucent misty edge, and characters past `tip` stay hidden. When `left_px`
/// or `right_px` is positive, the corresponding clipped edges fade softly to transparent via
/// per-glyph alpha (seamless over frosted glass and highlights without painting a solid mask).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextFade {
    pub solid: f32,
    pub tip: f32,
    pub left_px: f32,
    pub right_px: f32,
}

impl TextFade {
    pub const fn tail(solid: f32, tip: f32) -> Self {
        Self {
            solid,
            tip,
            left_px: 0.0,
            right_px: 0.0,
        }
    }

    pub const fn edges(left_px: f32, right_px: f32) -> Self {
        Self {
            solid: f32::MAX,
            tip: f32::MAX,
            left_px,
            right_px,
        }
    }

    pub const fn with_left(mut self, left_px: f32) -> Self {
        self.left_px = left_px;
        self
    }

    pub const fn with_right(mut self, right_px: f32) -> Self {
        self.right_px = right_px;
        self
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Content {
    Box,
    Text {
        text: Range<u32>,
        font: Font,
        color: Color,
        /// Horizontal highlight center, width and tint in the text node's local coordinates.
        sweep: Option<(f32, f32, Color)>,
        /// Soft misty reveal fade on the trailing (and optionally left-clipped) edge.
        fade: Option<TextFade>,
        /// Line-height multiplier for wrapped text (default 1.5).
        line_height: f32,
        /// Draws a strikethrough line across each rendered line.
        strike: bool,
        /// Draws an underline beneath each rendered line with opacity multiplier `0.0..=1.0`.
        underline: f32,
        /// Wraps to the container's width.
        wrap: bool,
        preformatted: bool,
        /// Wrapped lines in `Context::lines`. Without wrapping: empty, or the one truncated line.
        lines: Range<u32>,
        /// Truncated with a trailing ellipsis.
        ellipsis: bool,
        align: Align,
        /// Selected bytes of `text`; empty without a selection.
        selection: Range<u32>,
    },
    Input {
        text: Range<u32>,
        preedit: Range<u32>,
        /// IME caret bytes in the preedit text; non-empty marks the segment being converted.
        preedit_cursor: (u32, u32),
        caret: u32,
        /// Selected bytes of `text`; empty without a selection.
        selection: Range<u32>,
        /// Lines in `Context::input_lines`; one for a single-line input.
        lines: Range<u32>,
        /// Caret top left in the text area, in logical pixels, after scrolling.
        caret_at: (f32, f32),
        /// Left and up scroll, in logical pixels.
        scroll: (f32, f32),
        /// Baseline distance between lines, in logical pixels.
        advance: f32,
        placeholder: bool,
        focused: bool,
        caret_alpha: f32,
        size: f32,
    },
    /// `checked` is the fill progress, `mixed` the check-to-dash progress and `hover` the
    /// pointer's (0–1).
    Check {
        checked: f32,
        mixed: f32,
        hover: f32,
    },
    /// `on` is the selection progress and `hover` the pointer's (0–1).
    Radio {
        on: f32,
        hover: f32,
    },
    /// `on` is the progress, `hover` and `press` the pointer's (each 0–1).
    Switch {
        on: f32,
        hover: f32,
        press: f32,
    },
    /// Recorded by [`Ui::canvas`](crate::Ui::canvas) at `size`, taken from the previous frame.
    Drawing {
        cmds: Range<u32>,
        size: (f32, f32),
    },
    Image(Bitmap),
    Custom {
        key: u32,
        revision: Option<u64>,
    },
}

/// A canvas command, in logical pixels from the canvas's top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Cmd {
    Rect {
        rect: Rect,
        color: Color,
        radius: f32,
    },
    FadeRect {
        rect: Rect,
        surface: Color,
        strength: f32,
    },
    Line {
        from: (f32, f32),
        to: (f32, f32),
        width: f32,
        color: Color,
    },
    Circle {
        center: (f32, f32),
        radius: f32,
        width: f32,
        color: Color,
    },
    Text {
        at: (f32, f32),
        text: (u32, u32),
        font: Font,
        color: Color,
    },
    Icon {
        name: IconName,
        rect: Rect,
        color: Color,
    },
    Strokes {
        shapes: (u32, u32),
        width: f32,
        color: Color,
    },
}
