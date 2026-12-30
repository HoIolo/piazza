use cpui::{CursorIcon, Key, Sizing, Ui, accesskit::Role};

use crate::{chat_ui::motion::ease, skin, skin_tokens::motion_factor};

#[cfg(target_os = "macos")]
pub const MIN_WIDTH: f32 = 280.0;
#[cfg(not(target_os = "macos"))]
pub const MIN_WIDTH: f32 = 420.0;
pub const CHAT_MIN: f32 = 300.0;

const KEYS: [Key; 4] = [Key::Left, Key::Right, Key::Home, Key::End];

#[derive(Default)]
pub struct Width {
    preferred: Option<f32>,
    drag: Option<(f32, f32)>,
    current: f32,
    max: f32,
    settled: bool,
    persist: bool,
    changed: bool,
    media_expanded: bool,
    user_overrode_media: bool,
}

impl Width {
    pub fn load() -> Self {
        Self {
            preferred: super::panel_width_pref::load(),
            persist: true,
            ..Self::default()
        }
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn settled(&self) -> bool {
        self.settled
    }

    pub fn set_media_expanded(&mut self, active: bool) {
        if self.media_expanded != active {
            self.media_expanded = active;
            if active {
                self.user_overrode_media = false;
            }
        }
    }

    pub fn update(&mut self, ui: &mut Ui<'_>, open: bool, sidebar: f32) -> f32 {
        let window = ui.window_size().0;
        self.max = (window - sidebar - CHAT_MIN).max(MIN_WIDTH);
        if !open || ui.input().cancel || !ui.input().down {
            self.drag = None;
            self.commit();
        }
        if let Some((pointer, width)) = self.drag
            && let Some((x, _)) = ui.input().pointer
            && (pointer - x).abs() >= 0.5
        {
            if self.media_expanded {
                self.user_overrode_media = true;
            }
            self.set_preferred(Some(self.clamp(width + pointer - x)));
        }
        #[cfg(target_os = "macos")]
        let default = skin::layout().right_panel.min(window * 0.36);
        #[cfg(not(target_os = "macos"))]
        let default = 460.0_f32
            .max(skin::layout().right_panel)
            .min(window * 0.40);
        let base = self.clamp(self.preferred.unwrap_or(default));
        let video_w = self.clamp(base.max((window * 0.40).clamp(480.0, 540.0)));
        let boost = ui.animate_curve(
            "workspace-panel-media-boost",
            f32::from(self.media_expanded && !self.user_overrode_media),
            motion_factor("dur-base"),
            ease,
        );
        self.current = if self.dragging() {
            if self.user_overrode_media || !self.media_expanded {
                base
            } else {
                self.drag.map_or(video_w, |(_, start_w)| self.clamp(start_w))
            }
        } else if self.user_overrode_media {
            base
        } else {
            (base + (video_w - base) * boost).round()
        };
        let shown = ui.animate_curve(
            "workspace-panel-width",
            f32::from(open),
            motion_factor("dur-slow"),
            ease,
        );
        self.settled = open && (self.dragging() || shown >= 0.999);
        self.current * if self.dragging() { 1.0 } else { shown }
    }

    pub fn handle(&mut self, ui: &mut Ui<'_>) {
        let layout = skin::layout();
        let colors = skin::palette(ui.theme().is_dark());
        let active = ui.local("workspace-resize-active", || false);
        let emphasized = active || self.dragging();
        let line = ui.animate_curve(
            "workspace-resize-guide",
            if emphasized { 0.65 } else { 0.0 },
            motion_factor("dur-fast"),
            ease,
        );
        let pill = ui.animate_curve("workspace-resize-pill", f32::from(emphasized), 1.0, ease);
        let height = if self.dragging() {
            44.0
        } else {
            26.0 + 10.0 * pill
        };
        let tone = if self.dragging() {
            colors.secondary
        } else {
            colors.activity.mix(colors.tertiary, pill)
        };
        let width = self.current;
        let response = ui
            .canvas(layout.small, Sizing::FILL)
            .aria_role(Role::Splitter)
            .aria_label("调整右侧工作区宽度")
            .aria_value(format!(
                "{} 像素，范围 {} 到 {}",
                width, MIN_WIDTH, self.max
            ))
            .keys(&KEYS)
            .paint(|p| {
                super::panel_resize_style::draw_handle(
                    p,
                    height,
                    line,
                    tone,
                    colors.border_strong,
                    pill,
                )
            });
        ui.grab(&response);
        ui.local_mut(
            "workspace-resize-active",
            || false,
            |value| {
                *value = response.hovered() || response.focus_ring() > 0.0;
            },
        );
        if response.hovered() || self.dragging() {
            ui.set_cursor(CursorIcon::ResizeHorizontal);
        }
        if response.double_clicked() {
            self.user_overrode_media = false;
            self.set_preferred(None);
            ui.request_repaint();
        } else if response.hovered() && ui.input().pressed {
            self.drag = ui.input().pointer.map(|(x, _)| (x, self.current));
            ui.request_repaint();
        }
        let step = if ui.input().shift { 64.0 } else { 16.0 };
        for (key, next) in [
            (Key::Left, width + step),
            (Key::Right, width - step),
            (Key::Home, MIN_WIDTH),
            (Key::End, self.max),
        ] {
            if ui.key_pressed_on(&response, key) {
                if self.media_expanded {
                    self.user_overrode_media = true;
                }
                self.set_preferred(Some(self.clamp(next)));
                ui.request_repaint();
            }
        }
    }

    fn clamp(&self, width: f32) -> f32 {
        width.round().clamp(MIN_WIDTH, self.max)
    }

    fn set_preferred(&mut self, value: Option<f32>) {
        if self.preferred != value {
            self.preferred = value;
            self.changed = true;
        }
    }

    fn commit(&mut self) {
        if !std::mem::take(&mut self.changed) || !self.persist {
            return;
        }
        if let Err(error) = super::panel_width_pref::save(self.preferred) {
            eprintln!("保存工作区宽度失败：{error}");
        }
    }
}
