use std::sync::OnceLock;

use cpui::Color;

const TOKENS: &str = include_str!("../../src/design/tokens.css");

pub use crate::skin_motion::{fast_motion_factor, motion_factor};

pub struct Layout {
    pub sidebar: f32,
    pub settings_sidebar: f32,
    pub right_panel: f32,
    pub titlebar: f32,
    pub nav_row: f32,
    pub nav_indent: f32,
    pub content: f32,
    pub surface: f32,
    pub card: f32,
    pub row_radius: f32,
    pub item_radius: f32,
    pub tree_radius: f32,
    pub code_radius: f32,
    pub palette_radius: f32,
    pub bubble: f32,
    pub input: f32,
    pub tiny: f32,
    pub small: f32,
    pub medium: f32,
    pub gutter: f32,
    pub large: f32,
    pub thread_inset: f32,
    pub message_gap: f32,
    pub grouped_gap: f32,
}

pub fn layout() -> &'static Layout {
    static LAYOUT: OnceLock<Layout> = OnceLock::new();
    LAYOUT.get_or_init(|| Layout {
        sidebar: px("sidebar-w"),
        settings_sidebar: px("settings-sidebar-w"),
        right_panel: px("rightpanel-w"),
        titlebar: px("titlebar-h"),
        nav_row: px("sidebar-row-h"),
        nav_indent: px("sidebar-label-inset"),
        content: px("content-max-w"),
        surface: px("r-surface"),
        card: px("r-card"),
        row_radius: px("r-row"),
        item_radius: px("r-item"),
        tree_radius: px("r-tree"),
        code_radius: px("r-code"),
        palette_radius: px("r-palette"),
        bubble: px("r-bubble"),
        input: px("r-input"),
        tiny: px("sp-1"),
        small: px("sp-2"),
        medium: px("sp-3"),
        gutter: px("sp-4"),
        large: px("sp-6"),
        thread_inset: px("sp-8"),
        message_gap: px("message-gap"),
        grouped_gap: px("grouped-gap"),
    })
}

#[derive(Clone, Copy)]
pub struct SyntaxColors {
    pub comment: Color,
    pub keyword: Color,
    pub literal: Color,
    pub string: Color,
    pub variable: Color,
    pub attribute: Color,
    pub name: Color,
}

pub fn syntax(dark: bool) -> SyntaxColors {
    static LIGHT: OnceLock<SyntaxColors> = OnceLock::new();
    static DARK: OnceLock<SyntaxColors> = OnceLock::new();
    let slot = if dark { &DARK } else { &LIGHT };
    let build = || SyntaxColors {
        comment: color("syntax-comment", dark),
        keyword: color("syntax-keyword", dark),
        literal: color("syntax-literal", dark),
        string: color("syntax-string", dark),
        variable: color("syntax-variable", dark),
        attribute: color("syntax-attribute", dark),
        name: color("syntax-name", dark),
    };
    if crate::skin_custom::token("syntax-comment", dark).is_some() {
        build()
    } else {
        *slot.get_or_init(build)
    }
}

pub fn suggestion_colors() -> &'static [Color; 4] {
    static ACCENTS: OnceLock<[Color; 4]> = OnceLock::new();
    ACCENTS.get_or_init(|| {
        [
            "accent-explore",
            "accent-build",
            "accent-review",
            "accent-fix",
        ]
        .map(|name| color(name, false))
    })
}

pub fn px(name: &str) -> f32 {
    token(name, false)
        .trim_end_matches("px")
        .parse()
        .expect("Piazza layout token must use pixels")
}

pub fn color(name: &str, dark: bool) -> Color {
    if let Some(custom) = crate::skin_custom::token(name, dark) {
        return custom;
    }
    let value = token(name, dark);
    if let Some(hex) = value.strip_prefix('#') {
        return Color::hex(u32::from_str_radix(hex, 16).expect("Piazza hex color token"));
    }
    let (rgb, alpha) = value
        .strip_prefix("rgba(")
        .and_then(|value| value.strip_suffix(')'))
        .and_then(|value| value.rsplit_once(','))
        .expect("Piazza color token must use hex or rgba");
    let channels = rgb
        .split(',')
        .map(|channel| channel.trim().parse::<u32>().expect("RGBA channel"));
    let rgb = channels.fold(0, |rgb, channel| (rgb << 8) | channel);
    Color::hex(rgb).alpha(alpha.trim().parse().expect("RGBA opacity"))
}

pub fn token(name: &str, dark: bool) -> &'static str {
    type Tokens = std::collections::HashMap<&'static str, &'static str>;
    static INDEX: OnceLock<[Tokens; 2]> = OnceLock::new();
    let [light, overrides] = INDEX.get_or_init(|| {
        let (light, rest) = TOKENS.split_once("[data-theme='dark'] {").unwrap();
        [light, rest.split_once('}').unwrap().0].map(|block| {
            let mut map = Tokens::new();
            let entries = block
                .lines()
                .filter_map(|s| s.trim().strip_prefix("--")?.split_once(':'));
            for (key, value) in entries {
                map.entry(key)
                    .or_insert_with(|| value.split(';').next().unwrap().trim());
            }
            map
        })
    });
    if dark && let Some(value) = overrides.get(name) {
        return value;
    }
    light
        .get(name)
        .unwrap_or_else(|| panic!("Piazza token {name} is missing"))
}
