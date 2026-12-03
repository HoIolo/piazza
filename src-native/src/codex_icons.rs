use std::f32::consts::{FRAC_PI_2, PI};

use cpui::{Color, Rect, Stroke, Ui};

/// Exact Codex 20×20 ComposeIcon: single-pass SDF strokes + true arcs, snapped to physical pixels.
pub fn compose(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 20.0;
        let w = (1.33 * s).max(1.0);
        let r = 2.5 * s;
        let shapes = [
            Stroke::Line(9.5 * s, 4.0 * s, 6.5 * s, 4.0 * s),
            Stroke::Arc(6.5 * s, 6.5 * s, r, -PI, -FRAC_PI_2),
            Stroke::Line(4.0 * s, 6.5 * s, 4.0 * s, 13.5 * s),
            Stroke::Arc(6.5 * s, 13.5 * s, r, FRAC_PI_2, PI),
            Stroke::Line(6.5 * s, 16.0 * s, 13.5 * s, 16.0 * s),
            Stroke::Arc(13.5 * s, 13.5 * s, r, 0.0, FRAC_PI_2),
            Stroke::Line(16.0 * s, 13.5 * s, 16.0 * s, 10.5 * s),
            Stroke::Line(9.0 * s, 11.0 * s, 9.4 * s, 8.8 * s),
            Stroke::Line(9.4 * s, 8.8 * s, 14.3 * s, 3.9 * s),
            Stroke::Line(9.0 * s, 11.0 * s, 11.2 * s, 10.6 * s),
            Stroke::Line(11.2 * s, 10.6 * s, 16.1 * s, 5.7 * s),
            Stroke::Arc(
                15.2 * s,
                4.8 * s,
                1.27 * s,
                -3.0 * FRAC_PI_2 / 2.0,
                FRAC_PI_2 / 2.0,
            ),
        ];
        p.strokes(&shapes, w, color);
    });
}

/// Exact Codex 20×20 SearchIcon: single-pass 1.33px circle + handle.
pub fn search(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 20.0;
        let w = (1.33 * s).max(1.0);
        let shapes = [
            Stroke::Circle(9.0 * s, 9.0 * s, 5.0 * s),
            Stroke::Line(12.54 * s, 12.54 * s, 16.5 * s, 16.5 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}

/// Exact Codex 20×20 PanelLeftIcon: rounded 14×12 frame + left divider at x=7.5.
pub fn panel_left(ui: &mut Ui<'_>, size: f32, color: Color) {
    panel_frame(ui, size, color, Stroke::Line(7.5, 4.0, 7.5, 16.0));
}

/// Exact Codex 20×20 PanelRightIcon: rounded 14×12 frame + right divider at x=12.5.
pub fn panel_right(ui: &mut Ui<'_>, size: f32, color: Color) {
    panel_frame(ui, size, color, Stroke::Line(12.5, 4.0, 12.5, 16.0));
}

/// Exact Codex 20×20 PanelBottomIcon: rounded 14×12 frame + bottom divider at y=11.5.
pub fn panel_bottom(ui: &mut Ui<'_>, size: f32, color: Color) {
    panel_frame(ui, size, color, Stroke::Line(3.0, 11.5, 17.0, 11.5));
}

/// Exact Codex 20×20 MoreIcon: three crisp horizontal dots.
pub fn more(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 20.0;
        let d = (2.5 * s).max(2.0);
        let r = d * 0.5;
        for cx in [5.0, 10.0, 15.0] {
            p.rounded(Rect::new(cx * s - r, 10.0 * s - r, d, d), r, color);
        }
    });
}

/// Exact Codex 20×20 ArrowUpIcon for the composer send/steer button (1.5px stroke).
pub fn arrow_up(p: &mut cpui::Painter<'_>, ox: f32, oy: f32, size: f32, color: Color) {
    let s = size / 20.0;
    let w = (1.5 * s).max(1.2);
    let shapes = [
        Stroke::Line(
            ox + 10.0 * s,
            oy + 16.667 * s,
            ox + 10.0 * s,
            oy + 3.333 * s,
        ),
        Stroke::Line(
            ox + 4.167 * s,
            oy + 9.167 * s,
            ox + 10.0 * s,
            oy + 3.333 * s,
        ),
        Stroke::Line(
            ox + 10.0 * s,
            oy + 3.333 * s,
            ox + 15.833 * s,
            oy + 9.167 * s,
        ),
    ];
    p.strokes(&shapes, w, color);
}

/// Exact Codex 20×20 StopIcon: 11×11 rounded square (rx=1.25).
pub fn stop_square(p: &mut cpui::Painter<'_>, ox: f32, oy: f32, size: f32, color: Color) {
    let s = size / 20.0;
    p.rounded(
        Rect::new(ox + 4.5 * s, oy + 4.5 * s, 11.0 * s, 11.0 * s),
        1.25 * s,
        color,
    );
}

/// Exact React `ResumeIcon`: solid rounded right-pointing play triangle.
pub fn play_triangle(p: &mut cpui::Painter<'_>, ox: f32, oy: f32, size: f32, color: Color) {
    let s = size / 20.0;
    let shapes = [
        Stroke::Line(ox + 7.2 * s, oy + 5.6 * s, ox + 14.0 * s, oy + 10.0 * s),
        Stroke::Line(ox + 14.0 * s, oy + 10.0 * s, ox + 7.2 * s, oy + 14.4 * s),
        Stroke::Line(ox + 7.2 * s, oy + 14.4 * s, ox + 7.2 * s, oy + 5.6 * s),
        Stroke::Line(ox + 8.6 * s, oy + 7.6 * s, ox + 12.2 * s, oy + 10.0 * s),
        Stroke::Line(ox + 12.2 * s, oy + 10.0 * s, ox + 8.6 * s, oy + 12.4 * s),
        Stroke::Line(ox + 8.6 * s, oy + 12.4 * s, ox + 8.6 * s, oy + 7.6 * s),
        Stroke::Line(ox + 9.8 * s, oy + 10.0 * s, ox + 10.6 * s, oy + 10.0 * s),
    ];
    p.strokes(&shapes, (2.2 * s).max(1.8), color);
}

fn panel_frame(ui: &mut Ui<'_>, size: f32, color: Color, div: Stroke) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 20.0;
        let w = (1.33 * s).max(1.0);
        let r = 3.0 * s;
        let scaled_div = match div {
            Stroke::Line(x0, y0, x1, y1) => Stroke::Line(x0 * s, y0 * s, x1 * s, y1 * s),
            other => other,
        };
        let shapes = [
            Stroke::Line(6.0 * s, 4.0 * s, 14.0 * s, 4.0 * s),
            Stroke::Arc(14.0 * s, 7.0 * s, r, -FRAC_PI_2, 0.0),
            Stroke::Line(17.0 * s, 7.0 * s, 17.0 * s, 13.0 * s),
            Stroke::Arc(14.0 * s, 13.0 * s, r, 0.0, FRAC_PI_2),
            Stroke::Line(14.0 * s, 16.0 * s, 6.0 * s, 16.0 * s),
            Stroke::Arc(6.0 * s, 13.0 * s, r, FRAC_PI_2, PI),
            Stroke::Line(3.0 * s, 13.0 * s, 3.0 * s, 7.0 * s),
            Stroke::Arc(6.0 * s, 7.0 * s, r, -PI, -FRAC_PI_2),
            scaled_div,
        ];
        p.strokes(&shapes, w, color);
    });
}
