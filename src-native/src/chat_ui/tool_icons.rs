use std::f32::consts::{FRAC_PI_2, PI};

use cpui::{Color, IconName, Stroke, Ui};

use super::tool_format::{ToolKind, integration_source, tool_kind};

/// Renders crisp 16×16 Codex activity icon matching `src/design/icons/CodexIcon.tsx`.
pub fn render_tool_icon(ui: &mut Ui<'_>, tool_name: &str, size: f32, color: Color) {
    if tool_name == super::tool_images::IMAGE_ICON {
        return super::tool_images::icon(ui, size, color);
    }
    if integration_source(tool_name).is_some() {
        draw_integration(ui, size, color);
        return;
    }
    match tool_kind(tool_name) {
        ToolKind::Command => draw_terminal(ui, size, color),
        ToolKind::Read => draw_file(ui, size, color),
        ToolKind::Search => crate::codex_icons::search(ui, size, color),
        ToolKind::List => {
            ui.icon(IconName::Folder)
                .size(size)
                .text_color(color)
                .passive();
        }
        ToolKind::Edit => {
            ui.icon(IconName::Edit)
                .size(size)
                .text_color(color)
                .passive();
        }
        ToolKind::WebSearch | ToolKind::Web => {
            ui.icon(IconName::Globe)
                .size(size)
                .text_color(color)
                .passive();
        }
        ToolKind::Subagent => draw_subagent(ui, size, color),
        ToolKind::Other => draw_code(ui, size, color),
    }
}

fn draw_terminal(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 16.0;
        let w = (1.15 * s).max(1.0);
        let r = 2.2 * s;
        let shapes = [
            Stroke::Line(4.5 * s, 2.3 * s, 11.5 * s, 2.3 * s),
            Stroke::Arc(11.5 * s, 4.5 * s, r, -FRAC_PI_2, 0.0),
            Stroke::Line(13.7 * s, 4.5 * s, 13.7 * s, 11.5 * s),
            Stroke::Arc(11.5 * s, 11.5 * s, r, 0.0, FRAC_PI_2),
            Stroke::Line(11.5 * s, 13.7 * s, 4.5 * s, 13.7 * s),
            Stroke::Arc(4.5 * s, 11.5 * s, r, FRAC_PI_2, PI),
            Stroke::Line(2.3 * s, 11.5 * s, 2.3 * s, 4.5 * s),
            Stroke::Arc(4.5 * s, 4.5 * s, r, -PI, -FRAC_PI_2),
            Stroke::Line(5.0 * s, 6.4 * s, 6.6 * s, 8.0 * s),
            Stroke::Line(6.6 * s, 8.0 * s, 5.0 * s, 9.6 * s),
            Stroke::Line(8.4 * s, 9.5 * s, 11.0 * s, 9.5 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}

fn draw_file(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 16.0;
        let w = (1.15 * s).max(1.0);
        let shapes = [
            Stroke::Line(4.5 * s, 2.3 * s, 9.4 * s, 2.3 * s),
            Stroke::Line(9.4 * s, 2.3 * s, 12.9 * s, 5.8 * s),
            Stroke::Line(12.9 * s, 5.8 * s, 12.9 * s, 12.2 * s),
            Stroke::Arc(11.4 * s, 12.2 * s, 1.5 * s, 0.0, FRAC_PI_2),
            Stroke::Line(11.4 * s, 13.7 * s, 4.6 * s, 13.7 * s),
            Stroke::Arc(4.6 * s, 12.2 * s, 1.5 * s, FRAC_PI_2, PI),
            Stroke::Line(3.1 * s, 12.2 * s, 3.1 * s, 3.8 * s),
            Stroke::Arc(4.6 * s, 3.8 * s, 1.5 * s, -PI, -FRAC_PI_2),
            Stroke::Line(9.3 * s, 2.4 * s, 9.3 * s, 5.8 * s),
            Stroke::Line(9.3 * s, 5.8 * s, 12.8 * s, 5.8 * s),
            Stroke::Line(5.8 * s, 8.1 * s, 8.8 * s, 8.1 * s),
            Stroke::Line(5.8 * s, 10.6 * s, 10.2 * s, 10.6 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}

fn draw_code(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 16.0;
        let w = (1.25 * s).max(1.0);
        let shapes = [
            Stroke::Line(4.2 * s, 5.2 * s, 2.1 * s, 8.0 * s),
            Stroke::Line(2.1 * s, 8.0 * s, 4.2 * s, 10.8 * s),
            Stroke::Line(11.8 * s, 5.2 * s, 13.9 * s, 8.0 * s),
            Stroke::Line(13.9 * s, 8.0 * s, 11.8 * s, 10.8 * s),
            Stroke::Line(9.2 * s, 5.1 * s, 6.8 * s, 10.9 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}

fn draw_integration(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 16.0;
        let w = (1.15 * s).max(1.0);
        let r = 2.1 * s;
        let shapes = [
            Stroke::Circle(4.5 * s, 4.5 * s, r),
            Stroke::Circle(11.5 * s, 4.5 * s, r),
            Stroke::Circle(4.5 * s, 11.5 * s, r),
            Stroke::Circle(11.5 * s, 11.5 * s, r),
            Stroke::Line(6.0 * s, 10.0 * s, 10.0 * s, 6.0 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}

/// Exact Codex 16×16 alert circle icon (used in neutral `ErrorBlock`).
pub fn draw_alert(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 16.0;
        let w = (1.33 * s).max(1.1);
        let shapes = [
            Stroke::Circle(8.0 * s, 8.0 * s, 6.0 * s),
            Stroke::Line(8.0 * s, 5.2 * s, 8.0 * s, 8.2 * s),
            Stroke::Circle(8.0 * s, 10.6 * s, 0.55 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}

/// Crisp 16×16 1px-stroke forked-agent glyph for built-in subagent cards.
pub fn draw_subagent(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 16.0;
        let w = (1.15 * s).max(1.0);
        let r = 1.85 * s;
        let shapes = [
            // Root node (left)
            Stroke::Circle(3.8 * s, 8.0 * s, r),
            // Two delegated child nodes (top-right, bottom-right)
            Stroke::Circle(12.2 * s, 4.4 * s, r),
            Stroke::Circle(12.2 * s, 11.6 * s, r),
            // Trunk & clean fork branches
            Stroke::Line(5.65 * s, 8.0 * s, 8.0 * s, 8.0 * s),
            Stroke::Line(8.0 * s, 4.4 * s, 8.0 * s, 11.6 * s),
            Stroke::Line(8.0 * s, 4.4 * s, 10.35 * s, 4.4 * s),
            Stroke::Line(8.0 * s, 11.6 * s, 10.35 * s, 11.6 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}

/// Exact Lucide `Diff` (`±`) icon used in `FileChangeCard` badge.
pub fn draw_diff(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 16.0;
        let w = (1.35 * s).max(1.1);
        let shapes = [
            Stroke::Line(8.0 * s, 2.5 * s, 8.0 * s, 9.5 * s),
            Stroke::Line(4.5 * s, 6.0 * s, 11.5 * s, 6.0 * s),
            Stroke::Line(4.5 * s, 13.0 * s, 11.5 * s, 13.0 * s),
        ];
        p.strokes(&shapes, w, color);
    });
}
