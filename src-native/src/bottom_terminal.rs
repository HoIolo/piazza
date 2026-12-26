use cpui::{CursorIcon, Key, Sizing, Ui, accesskit::Role};

pub use crate::bottom_terminal_tabs::BottomTerminal;
use crate::{
    app::Piazza,
    chat_ui::motion::ease,
    skin,
    skin_tokens::{fast_motion_factor, motion_factor, px},
    workspace::panel_resize_style::{draw_horizontal_handle, pill_style},
};

const MIN_H: f32 = 140.0;
const KEYS: [Key; 4] = [Key::Up, Key::Down, Key::Home, Key::End];

pub fn render(app: &mut Piazza, ui: &mut Ui<'_>, allowed: bool) {
    let open = app.terminal_open && allowed;
    let max_h = (ui.window_size().1 * 0.65).max(MIN_H);
    let default_h = px("terminal-h").clamp(MIN_H, max_h);
    if app.terminal_height < MIN_H {
        app.terminal_height = default_h;
    }
    if !open || ui.input().cancel || !ui.input().down {
        app.terminal_dragging = false;
    }
    if app.terminal_dragging
        && let Some((_, py)) = ui.input().pointer
    {
        app.terminal_height = (ui.window_size().1 - py - skin::layout().small).clamp(MIN_H, max_h);
    }
    let progress = ui.animate_curve(
        "bottom-terminal-open",
        f32::from(open),
        motion_factor("dur-slow"),
        ease,
    );
    let shown = ui.animate_curve("bottom-terminal-opacity", f32::from(open), 1.0, ease);
    let height = app.terminal_height.clamp(MIN_H, max_h)
        * if app.terminal_dragging { 1.0 } else { progress };
    if height < 1.0 {
        return;
    }
    if open {
        app.bottom_terminal.ensure_tab(&app.cwd);
    }
    let gap = px("surface-gap").min(height);
    if gap >= 1.0 {
        resize_handle(app, ui, gap, (default_h, max_h), shown, open);
    }
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    ui.column()
        .w_fill()
        .h((height - gap).max(0.0))
        .rounded(layout.surface)
        .border(
            1,
            if colors.glass_active {
                colors.stage_border
            } else {
                colors.border_subtle
            },
        )
        .bg(colors.stage_bg)
        .overflow_hidden()
        .opacity(shown)
        .disabled(!open || app.terminal_dragging)
        .children(|ui| {
            let cwd = app.cwd.clone();
            if app.bottom_terminal.tab_bar(ui, &cwd) {
                app.terminal_open = false;
            }
            ui.column()
                .fill()
                .px(px("sp-3"))
                .pb(px("sp-2"))
                .children(|ui| app.bottom_terminal.body(ui));
        });
}

fn resize_handle(
    app: &mut Piazza,
    ui: &mut Ui<'_>,
    gap: f32,
    (default_h, max_h): (f32, f32),
    opacity: f32,
    open: bool,
) {
    let colors = skin::palette(ui.theme().is_dark());
    let active = ui.local("terminal-resize-active", || false) || app.terminal_dragging;
    let line = ui.animate_curve(
        "terminal-resize-guide",
        if active { 0.65 } else { 0.0 },
        fast_motion_factor(),
        ease,
    );
    let pill = ui.animate_curve("terminal-resize-pill", f32::from(active), 1.0, ease);
    let (pill_w, tone) = pill_style(app.terminal_dragging, pill, &colors);
    let (border, cur_h) = (colors.border_strong, app.terminal_height);
    let resp = ui
        .canvas(Sizing::FILL, gap)
        .aria_role(Role::Splitter)
        .aria_label("调整底部终端高度")
        .aria_value(format!("{cur_h:.0} 像素，范围 {MIN_H:.0} 到 {max_h:.0}"))
        .keys(&KEYS)
        .paint(move |p| {
            draw_horizontal_handle(p, pill_w, line * opacity, tone, border, pill, opacity)
        });
    ui.grab(&resp);
    let hot = resp.hovered() || resp.focus_ring() > 0.0;
    ui.local_mut("terminal-resize-active", || false, |v| *v = hot);
    if !open {
        return;
    }
    if resp.hovered() || app.terminal_dragging {
        ui.set_cursor(CursorIcon::ResizeVertical);
    }
    if resp.double_clicked() {
        (app.terminal_height, app.terminal_dragging) = (default_h, false);
        ui.request_repaint();
    } else if resp.hovered() && ui.input().pressed {
        app.terminal_dragging = true;
        ui.request_repaint();
    }
    let step = if ui.input().shift { 64.0 } else { 16.0 };
    for (k, next) in [
        (Key::Up, cur_h + step),
        (Key::Down, cur_h - step),
        (Key::Home, MIN_H),
        (Key::End, max_h),
    ] {
        if ui.key_pressed_on(&resp, k) {
            app.terminal_height = next.round().clamp(MIN_H, max_h);
            ui.request_repaint();
        }
    }
}
