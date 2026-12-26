use std::sync::OnceLock;

use cpui::Color;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum BackdropMode {
    Solid,
    Mica,
    #[default]
    Acrylic,
}

impl BackdropMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Mica => "mica",
            Self::Acrylic => "acrylic",
        }
    }

    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw {
            "solid" => Some(Self::Solid),
            "mica" => Some(Self::Mica),
            "acrylic" => Some(Self::Acrylic),
            _ => None,
        }
    }

    pub fn to_cpui(self) -> cpui::Backdrop {
        match self {
            Self::Solid => cpui::Backdrop::None,
            Self::Mica => cpui::Backdrop::Mica,
            Self::Acrylic => cpui::Backdrop::Acrylic,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Customization {
    pub preset: String,
    pub accent: Option<String>,
    pub contrast: u32,
    pub custom_surface: Option<String>,
    pub custom_ink: Option<String>,
    pub backdrop: BackdropMode,
    pub opaque_sidebar: bool,
}

impl Default for Customization {
    fn default() -> Self {
        Self {
            preset: "default".into(),
            accent: None,
            contrast: 50,
            custom_surface: None,
            custom_ink: None,
            backdrop: BackdropMode::default(),
            opaque_sidebar: false,
        }
    }
}

impl Customization {
    pub fn from_value(value: &Value) -> Self {
        let preset = find(value["preset"].as_str().unwrap_or("default"))
            .id
            .clone();
        let backdrop = value["backdrop"]
            .as_str()
            .and_then(BackdropMode::from_str_opt)
            .unwrap_or_else(|| {
                if value["opaqueSidebar"] == true {
                    BackdropMode::Solid
                } else {
                    BackdropMode::default()
                }
            });
        Self {
            preset,
            accent: value["accent"].as_str().and_then(normalize_hex),
            contrast: value["contrast"]
                .as_f64()
                .unwrap_or(50.0)
                .round()
                .clamp(25.0, 85.0) as u32,
            custom_surface: value["customSurface"].as_str().and_then(normalize_hex),
            custom_ink: value["customInk"].as_str().and_then(normalize_hex),
            backdrop,
            opaque_sidebar: backdrop == BackdropMode::Solid,
        }
    }

    pub fn set_backdrop(&mut self, backdrop: BackdropMode) {
        self.backdrop = backdrop;
        self.opaque_sidebar = backdrop == BackdropMode::Solid;
    }
}

#[derive(Deserialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub light: PresetPalette,
    pub dark: PresetPalette,
}

impl Preset {
    pub fn palette(&self, dark: bool) -> &PresetPalette {
        if dark { &self.dark } else { &self.light }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetPalette {
    pub surface: String,
    pub sidebar: String,
    pub ink: String,
    pub accent: String,
    pub diff_add: String,
    pub diff_del: String,
    pub syntax: std::collections::HashMap<String, String>,
}

pub fn presets() -> &'static [Preset] {
    static PRESETS: OnceLock<Vec<Preset>> = OnceLock::new();
    PRESETS.get_or_init(|| {
        let mut core = serde_json::from_str::<Vec<Preset>>(include_str!(
            "../design/themes/presetsCore.json"
        ))
        .expect("core themes");
        let extra = serde_json::from_str::<Vec<Preset>>(include_str!(
            "../design/themes/presetsExtra.json"
        ))
        .expect("extra themes");
        core.extend(extra);
        core
    })
}

pub fn find(id: &str) -> &'static Preset {
    presets()
        .iter()
        .find(|preset| preset.id == id)
        .unwrap_or(&presets()[0])
}

fn normalize_hex(raw: &str) -> Option<String> {
    let hex = raw.trim().strip_prefix('#')?;
    if (hex.len() != 3 && hex.len() != 6) || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let expanded = if hex.len() == 3 {
        hex.chars().flat_map(|c| [c, c]).collect()
    } else {
        hex.to_owned()
    };
    Some(format!("#{}", expanded.to_ascii_lowercase()))
}

pub fn color(hex: &str) -> Color {
    Color::hex(u32::from_str_radix(hex.trim_start_matches('#'), 16).expect("normalized RGB colors"))
}

pub fn hex(color: Color) -> String {
    let byte = |channel: f32| (channel * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(color.r),
        byte(color.g),
        byte(color.b)
    )
}

pub fn readable_on(bg: Color) -> Color {
    let linear = |c: f32| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(bg.r) + 0.7152 * linear(bg.g) + 0.0722 * linear(bg.b);
    Color::hex(if 1.05 / (luminance + 0.05) >= 3.5 {
        0xffffff
    } else {
        0x111216
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn loads_all_theme_presets_and_normalizes_imports() {
        assert_eq!(presets().len(), 10);
        let config = Customization::from_value(&json!({
            "preset": "nord", "accent": "#ABC", "contrast": 999, "customInk": "#wrong"
        }));
        assert_eq!(config.preset, "nord");
        assert_eq!(config.accent.as_deref(), Some("#aabbcc"));
        assert_eq!(config.contrast, 85);
        assert_eq!(config.custom_ink, None);
        assert_eq!(config.backdrop, BackdropMode::Acrylic);

        let legacy_solid = Customization::from_value(&json!({ "opaqueSidebar": true }));
        assert_eq!(legacy_solid.backdrop, BackdropMode::Solid);
        assert!(legacy_solid.opaque_sidebar);

        let explicit_mica =
            Customization::from_value(&json!({ "backdrop": "mica", "opaqueSidebar": true }));
        assert_eq!(explicit_mica.backdrop, BackdropMode::Mica);
        assert!(!explicit_mica.opaque_sidebar);
    }
}
