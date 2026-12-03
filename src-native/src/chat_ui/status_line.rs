use std::f32::consts::FRAC_PI_2;

use cpui::{Color, CursorIcon, Stroke, Ui};

use super::{format::format_duration, motion, state::UiState};
use crate::skin;

pub struct StatusProps {
    pub active: bool,
    pub compacting: bool,
    pub duration_ms: Option<u64>,
    pub responded: bool,
    pub expandable: bool,
    pub expanded: bool,
}

fn status_label(props: &StatusProps) -> String {
    if props.compacting {
        return match props.duration_ms.filter(|&ms| ms > 0) {
            Some(ms) => format!("正在压缩上下文 {}", format_duration(ms)),
            None => "正在压缩上下文".into(),
        };
    }
    if !props.active {
        return match props.duration_ms {
            Some(ms) => format!("耗时 {}", format_duration(ms)),
            None => "已完成".into(),
        };
    }
    if !props.responded {
        return "等待回复".into();
    }
    match props.duration_ms.filter(|&ms| ms > 0) {
        Some(ms) => format!("处理中 {}", format_duration(ms)),
        None => "处理中".into(),
    }
}

/// Exact React `StatusLine.tsx`: sweeping shimmer `等待回复` / `处理中 Ns` / `耗时 Ns` + chevron.
pub fn render(ui: &mut Ui<'_>, state: &mut UiState, id: usize, props: &StatusProps) -> bool {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let busy = props.active || props.compacting;
    let waiting = busy && !props.responded;
    let label = status_label(props);
    let hover_key = format!("status:{id}");
    let hovered = props.expandable && state.is_hovered(&hover_key);
    let rot = ui.animate(("status-chev", id), if props.expanded { 1.0 } else { 0.0 });
    let hi = colors.primary.alpha(if dark { 0.86 } else { 0.92 });
    let fg = if hovered {
        colors.primary
    } else {
        colors.tertiary
    };
    let mb = if waiting {
        0.0
    } else {
        skin::layout().message_gap
    };
    let mut toggled = false;
    ui.row().w_fill().pb(mb).children(|ui| {
        let (_, resp) = ui
            .row()
            .gap(6.0)
            .px(4.0)
            .py(2.0)
            .offset(-4.0, 0.0)
            .rounded(6.0)
            .items_center()
            .children_with_response(|ui| {
                if busy && !hovered {
                    motion::shimmer_text(ui, &label, 14.0, colors.tertiary, hi);
                } else {
                    ui.text(&label).text_size(14.0).text_color(fg).no_shrink();
                }
                if props.expandable {
                    rotating_chevron(ui, 13.0, rot * FRAC_PI_2, fg);
                }
            });
        state.track_hover(ui, resp.rect(), hover_key);
        if props.expandable && resp.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if props.expandable && resp.clicked() {
            toggled = true;
        }
    });
    toggled
}

/// Crisp single-pass 12×12 Codex chevron rotated by `angle` radians (0 = right, π/2 = down).
pub fn rotating_chevron(ui: &mut Ui<'_>, size: f32, angle: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let c = size * 0.5;
        let s = size / 12.0;
        let (sin, cos) = angle.sin_cos();
        let rot = |x: f32, y: f32| {
            let (dx, dy) = (x * s - c, y * s - c);
            (c + dx * cos - dy * sin, c + dx * sin + dy * cos)
        };
        let (x0, y0) = rot(4.5, 3.0);
        let (x1, y1) = rot(7.5, 6.0);
        let (x2, y2) = rot(4.5, 9.0);
        let shapes = [Stroke::Line(x0, y0, x1, y1), Stroke::Line(x1, y1, x2, y2)];
        p.strokes(&shapes, (1.25 * s).max(1.1), color);
    });
}
