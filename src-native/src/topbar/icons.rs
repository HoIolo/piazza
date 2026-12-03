use std::f32::consts::{FRAC_PI_2, PI};

use cpui::{Color, Stroke, Ui};

/// Exact Codex `summary` (`EnvIcon`) 20×20 icon: two hollow circles + two horizontal bars.
pub fn summary(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 20.0;
        let w = (1.33 * s).max(1.0);
        let shapes = [
            Stroke::Circle(4.86 * s, 5.83 * s, 2.50 * s),
            Stroke::Line(10.83 * s, 5.83 * s, 17.50 * s, 5.83 * s),
            Stroke::Circle(4.86 * s, 14.18 * s, 2.50 * s),
            Stroke::Line(10.83 * s, 14.18 * s, 17.50 * s, 14.18 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}

/// Exact Codex `FolderIcon` 20×20 1.33px stroke (`src/design/icons/index.tsx`).
pub fn folder(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 20.0;
        let w = (1.33 * s).max(1.0);
        let r = 1.5 * s;
        let shapes = [
            Stroke::Arc(4.5 * s, 6.5 * s, r, -PI, -FRAC_PI_2),
            Stroke::Line(4.5 * s, 5.0 * s, 7.6 * s, 5.0 * s),
            Stroke::Line(7.6 * s, 5.0 * s, 9.6 * s, 6.5 * s),
            Stroke::Line(9.6 * s, 6.5 * s, 15.5 * s, 6.5 * s),
            Stroke::Arc(15.5 * s, 8.0 * s, r, -FRAC_PI_2, 0.0),
            Stroke::Line(17.0 * s, 8.0 * s, 17.0 * s, 14.0 * s),
            Stroke::Arc(15.5 * s, 14.0 * s, r, 0.0, FRAC_PI_2),
            Stroke::Line(15.5 * s, 15.5 * s, 4.5 * s, 15.5 * s),
            Stroke::Arc(4.5 * s, 14.0 * s, r, FRAC_PI_2, PI),
            Stroke::Line(3.0 * s, 14.0 * s, 3.0 * s, 6.5 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}

/// Crisp 12×12 downward chevron (`OpenLocationButton` caret).
pub fn chevron_down(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 12.0;
        let shapes = [
            Stroke::Line(3.0 * s, 4.5 * s, 6.0 * s, 7.5 * s),
            Stroke::Line(6.0 * s, 7.5 * s, 9.0 * s, 4.5 * s),
        ];
        p.strokes(&shapes, (1.35 * s).max(1.1), color);
    });
}

/// Crisp Lucide `Diff` (`±`) icon for `EnvInfo` changes row.
pub fn diff_pm(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 16.0;
        let shapes = [
            Stroke::Line(8.0 * s, 2.5 * s, 8.0 * s, 9.5 * s),
            Stroke::Line(4.5 * s, 6.0 * s, 11.5 * s, 6.0 * s),
            Stroke::Line(4.5 * s, 12.5 * s, 11.5 * s, 12.5 * s),
        ];
        p.strokes(&shapes, (1.35 * s).max(1.1), color);
    });
}
