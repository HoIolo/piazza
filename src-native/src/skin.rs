use std::{cell::Cell, sync::OnceLock};

use cpui::Color;

#[cfg(test)]
pub use crate::skin_theme::theme;
pub use crate::skin_theme::theme_with_scale;
use crate::skin_tokens::color;
pub use crate::skin_tokens::{layout, suggestion_colors, syntax};

#[derive(Clone, Copy)]
pub struct Palette {
    pub sidebar: Color,
    pub sidebar_text: Color,
    pub sidebar_muted: Color,
    pub sidebar_highlight: Color,
    pub agent_sidebar: Color,
    pub agent_canvas: Color,
    pub agent_panel: Color,
    pub agent_accent: Color,
    pub agent_tint: Color,
    pub agent_border: Color,
    pub agent_scout: Color,
    pub agent_scout_tint: Color,
    pub agent_builder: Color,
    #[allow(dead_code)]
    pub agent_builder_tint: Color,
    pub canvas: Color,
    pub surface: Color,
    pub context_bar: Color,
    pub code: Color,
    pub bubble: Color,
    pub input: Color,
    pub hover: Color,
    pub selected: Color,
    pub sidebar_hover: Color,
    pub border: Color,
    pub border_subtle: Color,
    pub border_strong: Color,
    pub border_outline: Color,
    pub hairline: Color,
    pub popover_bg: Color,
    pub popover_border: Color,
    pub popover_shadow: Color,
    pub error: Color,
    pub danger_text: Color,
    pub danger_surface: Color,
    pub orange_access: Color,
    pub badge_input_text: Color,
    pub primary: Color,
    pub secondary: Color,
    pub tertiary: Color,
    pub activity: Color,
    pub blue: Color,
    pub blue_link: Color,
    pub diff_add: Color,
    pub diff_del: Color,
    pub send_btn: Color,
    pub send_btn_disabled: Color,
    pub text_on_dark: Color,
    pub composer_primary: Color,
    pub composer_primary_text: Color,
    pub slider_track: Color,
    pub slider_tick: Color,
    pub slider_tick_on: Color,
    pub skeleton_base: Color,
    pub skeleton_shine: Color,
}

thread_local! {
    static CUSTOM_PALETTES: Cell<Option<[Palette; 2]>> = const { Cell::new(None) };
}

pub fn set_customization(config: &crate::skin_presets::Customization) {
    let active = crate::skin_custom::apply(config);
    CUSTOM_PALETTES.set(active.then(|| [build_palette(false), build_palette(true)]));
}

pub fn palette(dark: bool) -> Palette {
    static LIGHT: OnceLock<Palette> = OnceLock::new();
    static DARK: OnceLock<Palette> = OnceLock::new();
    if let Some(custom) = CUSTOM_PALETTES.get() {
        return custom[usize::from(dark)];
    }
    let slot = if dark { &DARK } else { &LIGHT };
    *slot.get_or_init(|| build_palette(dark))
}

fn build_palette(dark: bool) -> Palette {
    let (sidebar, canvas, surface) = (
        color("bg-sidebar", dark),
        color("bg-canvas", dark),
        color("bg-surface", dark),
    );
    let custom_ink = crate::skin_custom::token("text-primary", dark).is_some();
    let soft_light = !dark && !custom_ink;
    let light_ink = if cfg!(windows) { color("text-primary", false) } else { Color::hex(0x424852) };
    let (primary, input) = (
        if soft_light {
            light_ink
        } else {
            color("text-primary", dark)
        },
        color("bg-input", dark),
    );
    let (
        agent_sidebar,
        agent_canvas,
        agent_panel,
        agent_accent,
        agent_tint,
        agent_border,
        agent_scout,
        agent_scout_tint,
        agent_builder,
        agent_builder_tint,
    ) = if dark {
        let accent = Color::hex(0x9da2ff);
        (
            sidebar,
            canvas,
            surface,
            accent,
            accent.alpha(0.16),
            color("border", true),
            Color::hex(0x75cff8),
            Color::hex(0x75cff8).alpha(0.14),
            Color::hex(0xf799ac),
            Color::hex(0xf799ac).alpha(0.14),
        )
    } else {
        let accent = Color::hex(0x5c60cc);
        (
            sidebar,
            canvas,
            surface,
            accent,
            accent.alpha(0.09),
            color("border", false),
            Color::hex(0x2884b8),
            Color::hex(0x2884b8).alpha(0.10),
            Color::hex(0xcf5d74),
            Color::hex(0xcf5d74).alpha(0.10),
        )
    };
    let sidebar_text = if soft_light {
        light_ink
    } else {
        color("sidebar-text", dark)
    };
    let sidebar_muted = if soft_light {
        light_ink.alpha(0.56)
    } else {
        color("sidebar-muted", dark)
    };
    let secondary = if soft_light {
        light_ink.alpha(0.76)
    } else {
        color("text-secondary", dark)
    };
    let tertiary = if soft_light {
        light_ink.alpha(0.56)
    } else {
        color("text-tertiary", dark)
    };
    let activity = if soft_light {
        light_ink.alpha(0.48)
    } else {
        color("text-activity", dark)
    };
    let send_btn = if soft_light && crate::skin_custom::token("send-btn", false).is_none() {
        Color::hex(0x3a404a)
    } else {
        color("send-btn", dark)
    };
    let composer_primary =
        if soft_light && crate::skin_custom::token("composer-primary", false).is_none() {
            Color::hex(0x3a404a)
        } else {
            color("composer-primary", dark)
        };
    Palette {
        sidebar,
        sidebar_text,
        sidebar_muted,
        sidebar_highlight: color("sidebar-row-highlight", dark),
        agent_sidebar,
        agent_canvas,
        agent_panel,
        agent_accent,
        agent_tint,
        agent_border,
        agent_scout,
        agent_scout_tint,
        agent_builder,
        agent_builder_tint,
        canvas,
        surface,
        context_bar: color("bg-context-bar", dark),
        code: color("bg-code", dark),
        bubble: color("bg-bubble", dark),
        input,
        hover: color("bg-hover", dark),
        selected: color("bg-sidebar-selected", dark),
        sidebar_hover: color("bg-sidebar-hover", dark),
        border: color("border", dark),
        border_subtle: color("border-subtle", dark),
        border_strong: color("border-strong", dark),
        border_outline: color("border-outline", dark),
        hairline: color("border-sidebar", dark),
        popover_bg: color("bg-popover", dark).alpha(1.0),
        popover_border: Color::hex(if dark { 0xffffff } else { 0x000000 }).alpha(if dark {
            0.16
        } else {
            0.12
        }),
        popover_shadow: Color::hex(0x000000).alpha(if dark { 0.5 } else { 0.14 }),
        error: color("text-error", dark),
        danger_text: color("danger-text", dark),
        danger_surface: color("danger-surface", dark),
        orange_access: color("orange-access", dark),
        badge_input_text: color("badge-input-text", dark),
        primary,
        secondary,
        tertiary,
        activity,
        blue: color("blue-switch", dark),
        blue_link: color("blue-link", dark),
        diff_add: color("diff-add", dark),
        diff_del: color("diff-del", dark),
        send_btn,
        send_btn_disabled: color("send-btn-disabled", dark),
        text_on_dark: color("text-on-dark", dark),
        composer_primary,
        composer_primary_text: color("composer-primary-text", dark),
        slider_track: color("slider-track", dark),
        slider_tick: color("slider-tick", dark),
        slider_tick_on: color("slider-tick-on", dark),
        skeleton_base: color("skeleton-base", dark),
        skeleton_shine: color("skeleton-shine", dark),
    }
}
