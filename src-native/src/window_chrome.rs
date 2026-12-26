use cpui::{Color, Place, Rect, Stroke, Ui};

use crate::skin;

const CLOSE_HOVER: Color = Color::hex(0xc42b1c);
const CLOSE_FG: Color = Color::hex(0xffffff);
pub const CONTROLS_WIDTH: f32 = 138.0;
pub const WORKSPACE_TOOLS_WIDTH: f32 = 64.0;

pub fn controls_width() -> f32 {
    if cfg!(target_os = "macos") {
        0.0
    } else {
        CONTROLS_WIDTH
    }
}

pub fn top_right_reserve() -> f32 {
    controls_width() + WORKSPACE_TOOLS_WIDTH
}

pub fn drag_spacer(ui: &mut Ui<'_>) {
    let (_, resp) = ui.row().fill().children_with_response(|_| {});
    if resp.double_clicked() {
        ui.toggle_maximize_window();
    } else if resp.hovered() && ui.input().pressed {
        ui.drag_window();
    }
}

/// Full-bleed draggable titlebar background: every non-button pixel (gaps, padding,
/// static icons/labels, top/bottom margins) drags the window and double-clicks to maximize,
/// while interactive buttons rendered inside `content` cleanly take pointer priority.
pub fn drag_titlebar(ui: &mut Ui<'_>, height: f32, content: impl FnOnce(&mut Ui<'_>)) {
    ui.stack().w_fill().h(height).children(|ui| {
        drag_spacer(ui);
        content(ui);
    });
}

/// Lets a double-clickable title chip also initiate native window drag once moved >= 3px
/// while held, preserving stationary double-click actions such as inline session rename.
pub fn drag_on_move(ui: &mut Ui<'_>, resp: &cpui::Response, key: &str) {
    let pointer = ui.pointer();
    let (pressed, down) = (ui.input().pressed, ui.input().down);
    let start = ui.local_mut(("win-drag-start", key), || None::<(f32, f32)>, |slot| {
        if resp.hovered() && pressed {
            *slot = pointer;
        } else if !down {
            *slot = None;
        }
        *slot
    });
    if let (Some((x0, y0)), Some((x, y))) = (start, pointer)
        && down
        && (x - x0).hypot(y - y0) >= 3.0
    {
        ui.local_mut(("win-drag-start", key), || None::<(f32, f32)>, |slot| {
            *slot = None;
        });
        ui.drag_window();
    }
}

pub fn overlay_controls(ui: &mut Ui<'_>) {
    let width = controls_width();
    if width > 0.0 {
        let x = (ui.window_size().0 - width).max(0.0);
        ui.overlay(Place::Exact(x, 0.0)).children(controls);
    }
}

pub(crate) fn controls(ui: &mut Ui<'_>) {
    if controls_width() == 0.0 {
        return;
    }
    let colors = skin::palette(ui.theme().is_dark());
    let h = skin::layout().titlebar;
    let cy = h * 0.5;
    ui.row().h(h).children(|ui| {
        if chrome_btn(
            ui,
            "最小化",
            h,
            colors.sidebar_hover,
            colors.selected,
            colors.secondary,
            colors.primary,
            |p, fg| p.strokes(&[Stroke::Line(18.0, cy, 28.0, cy)], 1.4, fg),
        ) {
            ui.minimize_window();
        }
        let max = ui.is_maximized();
        if chrome_btn(
            ui,
            if max { "向下还原" } else { "最大化" },
            h,
            colors.sidebar_hover,
            colors.selected,
            colors.secondary,
            colors.primary,
            move |p, fg| draw_maximize(p, cy, max, fg),
        ) {
            ui.toggle_maximize_window();
        }
        if chrome_btn(
            ui,
            "关闭",
            h,
            CLOSE_HOVER,
            CLOSE_HOVER.alpha(0.85),
            colors.secondary,
            CLOSE_FG,
            |p, fg| {
                let shapes = [
                    Stroke::Line(18.5, cy - 4.5, 27.5, cy + 4.5),
                    Stroke::Line(27.5, cy - 4.5, 18.5, cy + 4.5),
                ];
                p.strokes(&shapes, 1.4, fg);
            },
        ) {
            ui.close_window();
        }
    });
}

fn draw_maximize(p: &mut cpui::Painter<'_>, cy: f32, max: bool, fg: Color) {
    if max {
        let front = Stroke::rounded_rect(Rect::new(18.0, cy - 3.0, 7.5, 7.5), 1.0);
        p.strokes(&front, 1.35, fg);
        let back = [
            Stroke::Line(20.5, cy - 5.0, 27.0, cy - 5.0),
            Stroke::Line(27.5, cy - 4.5, 27.5, cy + 2.0),
        ];
        p.strokes(&back, 1.35, fg);
    } else {
        let sq = Stroke::rounded_rect(Rect::new(18.5, cy - 4.5, 9.0, 9.0), 1.2);
        p.strokes(&sq, 1.4, fg);
    }
}

#[allow(clippy::too_many_arguments)]
fn chrome_btn(
    ui: &mut Ui<'_>,
    label: &str,
    h: f32,
    hover_bg: Color,
    press_bg: Color,
    normal_fg: Color,
    hover_fg: Color,
    draw: impl FnOnce(&mut cpui::Painter<'_>, Color),
) -> bool {
    let resp = ui.canvas(46.0, h).aria_label(label).paint(|p| {
        let (hovered, pressed) = (p.response().hovered(), p.response().pressed());
        if pressed {
            p.rect(Rect::new(0.0, 0.0, 46.0, h), press_bg);
        } else if hovered {
            p.rect(Rect::new(0.0, 0.0, 46.0, h), hover_bg);
        }
        draw(
            p,
            if hovered || pressed {
                hover_fg
            } else {
                normal_fg
            },
        );
    });
    resp.clicked()
}
