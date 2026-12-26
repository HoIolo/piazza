use std::{cell::Cell, sync::OnceLock};

use cpui::Color;

use crate::skin_presets::BackdropMode;
#[cfg(test)]
pub use crate::skin_theme::theme;
pub use crate::skin_theme::theme_with_scale;
use crate::skin_tokens::color;
pub use crate::skin_tokens::{layout, suggestion_colors, syntax};

#[derive(Clone, Copy)]
pub struct Palette {
    pub window_bg: Color,
    pub stage_bg: Color,
    pub stage_border: Color,
    pub glass_active: bool,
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
    static BACKDROP_MODE: Cell<BackdropMode> = const { Cell::new(BackdropMode::Acrylic) };
    static BACKDROP_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static COLORED_PRESET: Cell<bool> = const { Cell::new(false) };
    static CUSTOM_TOKENS_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static STAGE_ALPHA_OVERRIDE: Cell<Option<f32>> = const { Cell::new(None) };
}

pub fn set_customization(config: &crate::skin_presets::Customization) {
    let tokens_active = crate::skin_custom::apply(config);
    CUSTOM_TOKENS_ACTIVE.set(tokens_active);
    BACKDROP_MODE.set(config.backdrop);
    COLORED_PRESET.set(config.preset != "default" || config.custom_surface.is_some());
    rebuild_cached_palettes();
}

pub fn set_backdrop_active(active: bool) -> bool {
    if BACKDROP_ACTIVE.get() == active {
        return false;
    }
    BACKDROP_ACTIVE.set(active);
    rebuild_cached_palettes();
    true
}

pub fn target_stage_alpha(dark: bool) -> f32 {
    if !BACKDROP_ACTIVE.get() || BACKDROP_MODE.get() == BackdropMode::Solid {
        return 1.0;
    }
    glass_alphas(BACKDROP_MODE.get(), dark, COLORED_PRESET.get()).1
}

pub fn set_stage_alpha_override(alpha: Option<f32>) {
    STAGE_ALPHA_OVERRIDE.set(alpha);
}

fn rebuild_cached_palettes() {
    let needs_cache = CUSTOM_TOKENS_ACTIVE.get()
        || (BACKDROP_ACTIVE.get() && BACKDROP_MODE.get() != BackdropMode::Solid);
    CUSTOM_PALETTES.set(needs_cache.then(|| [build_palette(false), build_palette(true)]));
}

pub(crate) fn glass_alphas(mode: BackdropMode, dark: bool, colored: bool) -> (f32, f32) {
    let (chrome, stage_total): (f32, f32) = match mode {
        BackdropMode::Solid => return (1.0, 1.0),
        BackdropMode::Acrylic => {
            if cfg!(target_os = "macos") {
                let chrome = match (dark, colored) {
                    (false, false) => 0.34,
                    (true, false) => 0.36,
                    (false, true) => 0.44,
                    (true, true) => 0.46,
                };
                (chrome, if dark { 0.83 } else { 0.87 })
            } else {
                let chrome = match (dark, colored) {
                    (false, false) => 0.46,
                    (true, false) => 0.42,
                    (false, true) => 0.54,
                    (true, true) => 0.50,
                };
                (chrome, if dark { 0.83 } else { 0.88 })
            }
        }
        BackdropMode::Mica => {
            if cfg!(target_os = "macos") {
                let chrome = match (dark, colored) {
                    (false, false) => 0.46,
                    (true, false) => 0.48,
                    (false, true) => 0.54,
                    (true, true) => 0.56,
                };
                (chrome, if dark { 0.84 } else { 0.88 })
            } else {
                let chrome = match (dark, colored) {
                    (false, false) => 0.22,
                    (true, false) => 0.24,
                    (false, true) => 0.34,
                    (true, true) => 0.36,
                };
                (chrome, if dark { 0.81 } else { 0.85 })
            }
        }
    };
    let stage_over = ((stage_total - chrome) / (1.0 - chrome)).clamp(0.0, 1.0);
    (chrome, stage_over)
}

pub fn palette(dark: bool) -> Palette {
    static LIGHT: OnceLock<Palette> = OnceLock::new();
    static DARK: OnceLock<Palette> = OnceLock::new();
    let mut base = if let Some(custom) = CUSTOM_PALETTES.get() {
        custom[usize::from(dark)]
    } else {
        let slot = if dark { &DARK } else { &LIGHT };
        *slot.get_or_init(|| build_palette(dark))
    };
    if let Some(alpha) = STAGE_ALPHA_OVERRIDE.get() {
        base.stage_bg = base.stage_bg.alpha(alpha.clamp(0.0, 1.0));
    }
    base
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
    let glass_active = BACKDROP_ACTIVE.get() && BACKDROP_MODE.get() != BackdropMode::Solid;
    let sidebar_text = if soft_light {
        light_ink
    } else {
        color("sidebar-text", dark)
    };
    let sidebar_muted = if glass_active {
        sidebar_text.alpha(0.68)
    } else if soft_light {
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
    let (chrome_a, stage_a) = if glass_active {
        glass_alphas(BACKDROP_MODE.get(), dark, COLORED_PRESET.get())
    } else {
        (1.0, 1.0)
    };
    let window_bg = if glass_active {
        sidebar.alpha(chrome_a)
    } else {
        sidebar
    };
    let stage_bg = if glass_active {
        canvas.alpha(stage_a)
    } else {
        canvas
    };
    let hairline = color("border-sidebar", dark);
    let stage_border = if glass_active {
        if dark {
            Color::hex(0xffffff).alpha(0.10)
        } else {
            Color::hex(0x000000).alpha(0.07)
        }
    } else {
        hairline
    };
    let input = if glass_active {
        input.alpha(if dark { 0.90 } else { 0.93 })
    } else {
        input
    };
    let popover_bg = color("bg-popover", dark).alpha(if glass_active { 0.97 } else { 1.0 });

    Palette {
        window_bg,
        stage_bg,
        stage_border,
        glass_active,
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
        hairline,
        popover_bg,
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

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use cpui::{Context, Offscreen};

    use super::*;
    use crate::{skin_presets::Customization, visual::Preview, visual_fixture::fixture};

    fn reset_skin() {
        set_stage_alpha_override(None);
        set_backdrop_active(false);
        set_customization(&Customization::default());
    }

    #[test]
    fn layered_glass_palette_maintains_chrome_stage_popover_hierarchy() {
        for mode in [BackdropMode::Acrylic, BackdropMode::Mica] {
            for dark in [false, true] {
                let mut config = Customization::default();
                config.set_backdrop(mode);
                set_customization(&config);
                set_stage_alpha_override(None);
                set_backdrop_active(true);

                let p = palette(dark);
                assert!(p.glass_active);
                assert!(p.window_bg.a > 0.1 && p.window_bg.a < 0.6);
                let combined_stage = p.stage_bg.a + p.window_bg.a * (1.0 - p.stage_bg.a);
                assert!(
                    combined_stage >= 0.78 && combined_stage <= 0.90,
                    "mode={mode:?} dark={dark} combined_stage={combined_stage}"
                );
                assert!(p.window_bg.a < combined_stage);
                assert!(p.popover_bg.a >= 0.95);
            }
        }

        // Solid mode or inactive compositor cleanly falls back to fully opaque colors.
        set_backdrop_active(false);
        let p = palette(true);
        assert!(!p.glass_active);
        assert_eq!(p.window_bg.a, 1.0);
        assert_eq!(p.stage_bg.a, 1.0);
        reset_skin();
    }

    #[test]
    fn offscreen_scene_outputs_layered_premultiplied_alpha_when_backdrop_active() {
        for (dark, appearance) in [
            (false, cpui::Appearance::Light),
            (true, cpui::Appearance::Dark),
        ] {
            reset_skin();
            let mut app = Preview(fixture(false));
            let mut context = Context::new(theme(dark));
            context.set_appearance(appearance);
            context.set_backdrop(cpui::Backdrop::Acrylic);
            context.set_backdrop_active(true);
            let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
            let start = Instant::now();
            for i in 0..8 {
                context.input.time = Some(start + Duration::from_millis(i * 40));
                context.frame(&mut target, &mut app);
            }
            let frame = target.snapshot();
            let at = |x: u32, y: u32| frame.pixels[(y * frame.width + x) as usize];

            // Top-left sidebar chrome should be visibly translucent premultiplied glass.
            let chrome_px = at(12, 12);
            let chrome_a = chrome_px >> 24;
            assert!(
                chrome_a > 20 && chrome_a < 165,
                "dark={dark}: expected translucent sidebar chrome pixel, got {chrome_px:08x}"
            );

            // Empty main stage interior should be higher-opacity frosted glass for crisp readability.
            let stage_px = at(320, 120);
            let stage_a = stage_px >> 24;
            assert!(
                stage_a > chrome_a + 60 && stage_a < 245,
                "dark={dark}: expected frosted stage alpha > chrome: chrome={chrome_a}, stage={stage_px:08x}"
            );

            // Every rendered pixel must maintain valid premultiplied ARGB invariants (R,G,B <= A).
            for &px in &frame.pixels {
                let a = px >> 24;
                let r = (px >> 16) & 0xff;
                let g = (px >> 8) & 0xff;
                let b = px & 0xff;
                assert!(
                    r <= a && g <= a && b <= a,
                    "dark={dark}: invalid premultiplied pixel {px:08x}"
                );
            }

            // Long overflowing sidebar session titles must fade by glyph alpha without painting
            // an opaque solid background patch over the right edge of the frosted glass sidebar.
            let sidebar_w = layout().sidebar as u32;
            for y in 110..360 {
                let edge_px = at(sidebar_w - 14, y);
                let edge_a = edge_px >> 24;
                assert!(
                    edge_a <= chrome_a + 40,
                    "dark={dark}: unexpected opaque fade patch on sidebar right edge at y={y}: chrome_a={chrome_a}, px={edge_px:08x}"
                );
            }
        }

        // In a real conversation view with bottom/top timeline fades, empty stage pixels along the
        // left margin of the chat stage must stay bit-for-bit uniform across the timeline, bottom
        // fade zone, and composer gutter (zero horizontal color-banding seam).
        for (dark, appearance) in [
            (false, cpui::Appearance::Light),
            (true, cpui::Appearance::Dark),
        ] {
            reset_skin();
            let mut app = Preview(fixture(true));
            let mut context = Context::new(theme(dark));
            context.set_appearance(appearance);
            context.set_backdrop(cpui::Backdrop::Acrylic);
            context.set_backdrop_active(true);
            let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
            let start = Instant::now();
            for i in 0..8 {
                context.input.time = Some(start + Duration::from_millis(i * 40));
                context.frame(&mut target, &mut app);
            }
            let frame = target.snapshot();
            let at = |x: u32, y: u32| frame.pixels[(y * frame.width + x) as usize];
            let margin_x = layout().sidebar as u32 + 24;
            let reference = at(margin_x, 300);
            for y in 64..790 {
                let px = at(margin_x, y);
                assert_eq!(
                    px, reference,
                    "dark={dark}: stage color seam at ({margin_x}, {y}): got {px:08x}, expected {reference:08x}"
                );
            }
        }
        reset_skin();
    }
}
