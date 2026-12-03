use cpui::{Color, Rect, Ui};

use super::state::now_ms;
use crate::skin;

/// Exact React `MessageListSkeleton.tsx` + `Skeleton.module.css`:
/// 2 user-right + 2 assistant multi-line blocks with 1.4s sweeping shimmer.
pub fn render(ui: &mut Ui<'_>, width: f32, stage_width: f32) {
    ui.request_repaint();
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let inner = (width - layout.gutter * 2.0).max(160.0);
    let fade = ui.animate_from("msg-skeleton-fade", 0.0, 1.0, 1.0);
    let phase = skeleton_phase();
    ui.scroll()
        .w(stage_width)
        .h_fill()
        .items_center()
        .children(|ui| {
            ui.column()
                .w(width)
                .px(layout.gutter)
                .pt(layout.large)
                .pb(layout.thread_inset)
                .opacity(fade)
                .children(|ui| {
                    user_bar(
                        ui,
                        inner * 0.42,
                        38.0,
                        phase,
                        colors.skeleton_base,
                        colors.skeleton_shine,
                    );
                    assistant_group(
                        ui,
                        inner,
                        &[(0.28, 13.0), (0.94, 15.0), (0.88, 15.0), (0.62, 15.0)],
                        24.0,
                        phase,
                        colors.skeleton_base,
                        colors.skeleton_shine,
                    );
                    user_bar(
                        ui,
                        inner * 0.30,
                        38.0,
                        phase,
                        colors.skeleton_base,
                        colors.skeleton_shine,
                    );
                    assistant_group(
                        ui,
                        inner,
                        &[(0.90, 15.0), (0.70, 15.0)],
                        0.0,
                        phase,
                        colors.skeleton_base,
                        colors.skeleton_shine,
                    );
                });
        });
}

fn skeleton_phase() -> f32 {
    let raw = (now_ms() % 1400) as f32 / 1400.0;
    let eased = raw * raw * (3.0 - 2.0 * raw);
    -0.35 + eased * 1.70
}

fn user_bar(ui: &mut Ui<'_>, w: f32, h: f32, phase: f32, base: Color, shine: Color) {
    ui.row()
        .w_fill()
        .pt(24.0)
        .pb(20.0)
        .justify_end()
        .children(|ui| shimmer_bar(ui, w, h, phase, base, shine));
}

fn assistant_group(
    ui: &mut Ui<'_>,
    inner: f32,
    bars: &[(f32, f32)],
    pb: f32,
    phase: f32,
    base: Color,
    shine: Color,
) {
    ui.column().w_fill().gap(12.0).pb(pb).children(|ui| {
        for &(pct, h) in bars {
            shimmer_bar(ui, inner * pct, h, phase, base, shine);
        }
    });
}

fn shimmer_bar(ui: &mut Ui<'_>, w: f32, h: f32, phase: f32, base: Color, shine: Color) {
    let w = w.max(24.0);
    ui.canvas(w, h).passive().paint(move |p| {
        p.rounded(Rect::new(0.0, 0.0, w, h), 5.0, base);
        let center = phase * w;
        let band = (w * 0.48).max(56.0);
        for step in 0..10 {
            let frac = 1.0 - step as f32 / 10.0;
            let half = band * 0.5 * frac;
            let x0 = (center - half).max(0.0);
            let x1 = (center + half).min(w);
            if x1 - x0 >= 10.0 {
                p.rounded(Rect::new(x0, 0.0, x1 - x0, h), 5.0, shine.alpha(0.095));
            }
        }
    });
}
