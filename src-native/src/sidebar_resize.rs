use cpui::{CursorIcon, Key, Rect, Sizing, Ui, accesskit::Role};

use crate::{
    chat_ui::motion::ease,
    skin,
    skin_tokens::{fast_motion_factor, px},
};

pub const MIN_WIDTH: f32 = 210.0;
pub const MAX_WIDTH: f32 = 440.0;
const CENTER_MIN: f32 = 360.0;
const KEYS: [Key; 4] = [Key::Left, Key::Right, Key::Home, Key::End];

pub fn max_width(window_w: f32) -> f32 {
    (window_w - CENTER_MIN).clamp(MIN_WIDTH, MAX_WIDTH)
}

pub fn render(ui: &mut Ui<'_>, preferred: &mut f32, dragging: &mut bool) {
    let max = max_width(ui.window_size().0);
    let line_color = skin::palette(ui.theme().is_dark()).primary.alpha(0.24);
    let active = ui.local("sidebar-resize-active", || false);
    let emphasized = active || *dragging;
    let alpha = ui.animate_curve(
        "sidebar-resize-line",
        f32::from(emphasized),
        fast_motion_factor(),
        ease,
    );
    let width = *preferred;
    let response = ui
        .canvas(6.0, Sizing::FILL)
        .aria_role(Role::Splitter)
        .aria_label("调整左侧边栏宽度")
        .aria_value(format!("{width:.0} 像素，范围 {MIN_WIDTH:.0} 到 {max:.0}"))
        .keys(&KEYS)
        .paint(move |p| {
            let (w, h) = p.size();
            if alpha <= 0.01 || h <= 0.0 {
                return;
            }
            for slice in 0..32 {
                let t = slice as f32 / 32.0;
                let fade = (t.min(1.0 - t) / 0.25).min(1.0) * alpha;
                p.rect(
                    Rect::new(w - 1.0, h * t, 1.0, h / 32.0 + 0.5),
                    line_color.alpha(line_color.a * fade),
                );
            }
        });
    ui.grab(&response);
    ui.local_mut(
        "sidebar-resize-active",
        || false,
        |value| *value = response.hovered() || response.focus_ring() > 0.0,
    );
    if response.hovered() || *dragging {
        ui.set_cursor(CursorIcon::ResizeHorizontal);
    }
    if response.double_clicked() {
        *preferred = px("sidebar-w");
        *dragging = false;
        ui.request_repaint();
    } else if response.hovered() && ui.input().pressed {
        *dragging = true;
        ui.request_repaint();
    }
    let step = if ui.input().shift { 48.0 } else { 16.0 };
    for (key, next) in [
        (Key::Right, width + step),
        (Key::Left, width - step),
        (Key::Home, MIN_WIDTH),
        (Key::End, max),
    ] {
        if ui.key_pressed_on(&response, key) {
            *preferred = next.round().clamp(MIN_WIDTH, max);
            ui.request_repaint();
        }
    }
}
