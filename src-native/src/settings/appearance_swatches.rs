use std::f32::consts::{FRAC_PI_4, TAU};

use cpui::{Color, CursorIcon, Rect, Stroke, Ui};

use crate::{chat_ui::motion::ease, skin, skin_presets, skin_tokens::fast_motion_factor};

const SWATCHES: [(&str, Option<&str>); 8] = [
    ("跟随主题", None),
    ("经典蓝", Some("#0285ff")),
    ("极光紫", Some("#8b5cf6")),
    ("翡翠绿", Some("#10b981")),
    ("琥珀橙", Some("#f97316")),
    ("玫瑰粉", Some("#ec4899")),
    ("绯红", Some("#ef4444")),
    ("石墨", Some("#52525b")),
];

pub(super) fn swatches(ui: &mut Ui<'_>, selected: &mut Option<String>, default: &str) {
    let colors = skin::palette(ui.theme().is_dark());
    let custom_active = selected
        .as_deref()
        .is_some_and(|hex| !SWATCHES.iter().any(|(_, c)| *c == Some(hex)));
    ui.row().gap(3.0).items_center().children(|ui| {
        for (name, color) in SWATCHES {
            let active = selected.as_deref() == color;
            let fill = color.map(skin_presets::color);
            let label = if active {
                format!("{name}，已选中")
            } else {
                name.into()
            };
            let hover = ui.local(("swatch-hover", name), || false);
            let lift = ui.animate_curve(
                ("swatch", name),
                f32::from(hover),
                fast_motion_factor(),
                ease,
            );
            let ring = ui.animate_curve(
                ("swatch-ring", name),
                f32::from(active),
                fast_motion_factor(),
                ease,
            );
            let surface = colors.surface;
            let blue = colors.blue;
            let border = colors.border_strong;
            let (_, swatch) = ui
                .row()
                .size(26.0, 26.0)
                .center()
                .offset(0.0, -lift)
                .as_button(label, None)
                .children_with_response(|ui| {
                    ui.canvas(26.0, 26.0).passive().paint(move |p| {
                        paint_swatch(p, fill, border, surface, blue, ring, active);
                    });
                });
            ui.local_mut(
                ("swatch-hover", name),
                || false,
                |hovered| *hovered = swatch.hovered(),
            );
            if swatch.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if swatch.clicked() {
                *selected = color.map(str::to_owned);
            }
        }
        let mut color = skin_presets::color(selected.as_deref().unwrap_or(default));
        ui.row().pl(2.0).items_center().children(|ui| {
            if ui
                .color_picker(&mut color)
                .compact_active(custom_active)
                .changed()
            {
                *selected = Some(skin_presets::hex(color));
            }
        });
    });
}

fn paint_swatch(
    p: &mut cpui::Painter<'_>,
    fill: Option<Color>,
    border: Color,
    surface: Color,
    blue: Color,
    ring: f32,
    active: bool,
) {
    if ring > 0.01 {
        p.rounded(Rect::new(0.0, 0.0, 26.0, 26.0), 13.0, blue.alpha(ring));
        p.rounded(Rect::new(1.5, 1.5, 23.0, 23.0), 11.5, surface.alpha(ring));
    }
    let disc = Rect::new(2.0, 2.0, 22.0, 22.0);
    if let Some(color) = fill {
        p.rounded(disc, 11.0, border);
        p.rounded(disc.inset(1.0, 1.0), 10.0, color);
        if active {
            let fg = skin_presets::readable_on(color);
            let lines = [
                Stroke::Line(9.5, 13.2, 11.8, 15.5),
                Stroke::Line(11.8, 15.5, 16.6, 10.7),
            ];
            p.strokes(&lines, 1.6, fg);
        }
    } else {
        paint_conic_disc(p, 13.0, 13.0, 10.5, border);
    }
}

fn paint_conic_disc(p: &mut cpui::Painter<'_>, cx: f32, cy: f32, r: f32, border: Color) {
    let stops = [
        Color::hex(0x0285ff),
        Color::hex(0x8b5cf6),
        Color::hex(0x10b981),
        Color::hex(0xf97316),
        Color::hex(0xec4899),
        Color::hex(0x0285ff),
    ];
    let n = 48usize;
    let step = TAU / n as f32;
    for i in 0..n {
        let frac = i as f32 / n as f32 * (stops.len() - 1) as f32;
        let idx = (frac as usize).min(stops.len() - 2);
        let color = stops[idx].mix(stops[idx + 1], frac - idx as f32);
        let a0 = FRAC_PI_4 + i as f32 * step;
        let arc = Stroke::Arc(cx, cy, r * 0.52, a0, a0 + step * 1.15);
        p.strokes(&[arc], r * 0.96, color);
    }
    p.strokes(&[Stroke::Circle(cx, cy, r)], 1.25, border);
}
