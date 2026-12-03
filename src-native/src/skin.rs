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
    pub agent_honey: Color,
    pub agent_tint: Color,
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
    let (oat, leaf_ink, primary, input) = (
        color("agent-oat", dark),
        color("agent-leaf-ink", dark),
        color("text-primary", dark),
        color("bg-input", dark),
    );
    let agent_panel = surface.mix(oat, 0.39);
    let agent_accent = leaf_ink.mix(primary, 0.11);
    Palette {
        sidebar,
        sidebar_text: color("sidebar-text", dark),
        sidebar_muted: color("sidebar-muted", dark),
        sidebar_highlight: color("sidebar-row-highlight", dark),
        agent_sidebar: sidebar.mix(oat, 0.43),
        agent_canvas: canvas.mix(oat, 0.22),
        agent_panel,
        agent_accent,
        agent_honey: color("agent-honey", dark),
        agent_tint: agent_panel.mix(agent_accent, 0.11),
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
        secondary: color("text-secondary", dark),
        tertiary: color("text-tertiary", dark),
        activity: color("text-activity", dark),
        blue: color("blue-switch", dark),
        blue_link: color("blue-link", dark),
        diff_add: color("diff-add", dark),
        diff_del: color("diff-del", dark),
        send_btn: color("send-btn", dark),
        send_btn_disabled: color("send-btn-disabled", dark),
        text_on_dark: color("text-on-dark", dark),
        composer_primary: color("composer-primary", dark),
        composer_primary_text: color("composer-primary-text", dark),
        slider_track: color("slider-track", dark),
        slider_tick: color("slider-tick", dark),
        slider_tick_on: color("slider-tick-on", dark),
        skeleton_base: color("skeleton-base", dark),
        skeleton_shine: color("skeleton-shine", dark),
    }
}
