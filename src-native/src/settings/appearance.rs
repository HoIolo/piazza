use std::time::{Duration, Instant};

use cpui::{Appearance, Ui};
use serde_json::json;

use super::{
    appearance_controls, appearance_grid,
    general::{read_settings, set_setting},
    primitives,
};
use crate::{skin, skin_presets::Customization};

#[derive(Default)]
pub(super) struct AppearancePane {
    prefs: Option<Preferences>,
    controls: appearance_controls::Controls,
    pending: Option<Instant>,
}

struct Preferences {
    mode: String,
    font: String,
    colors: Customization,
}

impl Preferences {
    fn load() -> Self {
        let saved = read_settings();
        Self {
            mode: saved["theme"].as_str().unwrap_or("system").into(),
            font: saved["fontSize"].as_str().unwrap_or("normal").into(),
            colors: Customization::from_value(&saved["appearance"]),
        }
    }

    fn apply(&self, ui: &mut Ui<'_>) {
        let font = crate::skin_theme::font_size(&self.font);
        ui.set_backdrop(self.colors.backdrop.to_cpui());
        skin::set_customization(&self.colors);
        ui.set_themes(
            skin::theme_with_scale(false, font),
            skin::theme_with_scale(true, font),
        );
    }
}

impl AppearancePane {
    pub fn flush(&mut self, error: &mut Option<String>) -> bool {
        if self.pending.take().is_none() {
            return false;
        }
        let Some(prefs) = &self.prefs else {
            return false;
        };
        report(set_setting("appearance", json!(prefs.colors)), error)
    }

    pub fn ui(&mut self, ui: &mut Ui<'_>, error: &mut Option<String>) -> bool {
        let existing_flush =
            self.pending.is_some_and(|at| at.elapsed() >= save_delay()) && self.flush(error);
        let prefs = self.prefs.get_or_insert_with(Preferences::load);
        let mut before = prefs.colors.clone();
        let mut saved = existing_flush;
        let mut immediate = false;
        let dark = ui.theme().is_dark();
        primitives::card(ui, Some("主题与配色"), |ui| {
            primitives::row(
                ui,
                "明暗模式",
                Some("同步写入 settings.json，与窗口标题栏和系统材质保持一致"),
                |ui| {
                    let mode = if prefs.mode == "system" {
                        if dark { "dark" } else { "light" }
                    } else {
                        &prefs.mode
                    };
                    if let Some(mode) =
                        primitives::segmented(ui, &[("light", "浅色"), ("dark", "深色")], mode)
                    {
                        let mut colors = prefs.colors.clone();
                        colors.custom_surface = None;
                        colors.custom_ink = None;
                        if report(
                            super::general::set_settings(
                                json!({ "theme": mode, "appearance": colors }),
                            ),
                            error,
                        ) {
                            prefs.mode = mode.into();
                            prefs.colors = colors;
                            before = prefs.colors.clone();
                            self.pending = None;
                            ui.set_appearance(if mode == "dark" {
                                Appearance::Dark
                            } else {
                                Appearance::Light
                            });
                            prefs.apply(ui);
                            saved = true;
                        }
                    }
                },
            );
            if let Some(preset) = appearance_grid::render(ui, &prefs.colors.preset) {
                prefs.colors.preset = preset.into();
                prefs.colors.custom_surface = None;
                prefs.colors.custom_ink = None;
                immediate = true;
            }
        });
        self.controls.ui(ui, &mut prefs.colors);
        primitives::card(ui, Some("排版"), |ui| {
            primitives::row(
                ui,
                "对话字号",
                Some("调节聊天消息正文与代码块的基础字号"),
                |ui| {
                    if let Some(font) = primitives::segmented(
                        ui,
                        &[("compact", "紧凑"), ("normal", "标准"), ("large", "宽松")],
                        &prefs.font,
                    ) && report(set_setting("fontSize", json!(font)), error)
                    {
                        prefs.font = font.into();
                        prefs.apply(ui);
                        saved = true;
                    }
                },
            );
        });
        if prefs.colors != before {
            prefs.apply(ui);
            self.pending = Some(Instant::now());
        }
        if immediate {
            saved |= self.flush(error);
        }
        if self.pending.is_some() {
            ui.request_repaint();
        }
        saved
    }
}

fn save_delay() -> Duration {
    let ms: u64 = crate::skin_tokens::token("dur-base", false)
        .trim_end_matches("ms")
        .parse()
        .expect("settings duration");
    Duration::from_millis(ms)
}

fn report(result: Result<(), String>, error: &mut Option<String>) -> bool {
    let success = result.is_ok();
    *error = result.err();
    success
}
