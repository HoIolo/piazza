use std::{cell::RefCell, collections::HashMap};

use cpui::Color;

use crate::skin_presets::{Customization, color, find, readable_on};

type Tokens = HashMap<&'static str, Color>;

thread_local! {
    static ACTIVE: RefCell<Option<[Tokens; 2]>> = const { RefCell::new(None) };
}

pub fn apply(config: &Customization) -> bool {
    let has_color_override = config.preset != "default"
        || config.accent.is_some()
        || config.contrast != 50
        || config.custom_surface.is_some()
        || config.custom_ink.is_some();
    let map = has_color_override.then(|| [build(false, config), build(true, config)]);
    let active = map.is_some();
    ACTIVE.with(|current| *current.borrow_mut() = map);
    active
}

pub fn token(name: &str, dark: bool) -> Option<Color> {
    ACTIVE.with_borrow(|active| active.as_ref()?.get(usize::from(dark))?.get(name).copied())
}

fn build(dark: bool, config: &Customization) -> Tokens {
    let preset = find(&config.preset).palette(dark);
    let preset_ink = if !dark && config.preset == "default" {
        "#424852"
    } else {
        &preset.ink
    };
    let ink = color(config.custom_ink.as_deref().unwrap_or(preset_ink));
    let surface = color(config.custom_surface.as_deref().unwrap_or(&preset.surface));
    let accent = color(config.accent.as_deref().unwrap_or(&preset.accent));
    let sidebar = if config.custom_surface.is_some() {
        surface.mix(Color::hex(0), if dark { 0.22 } else { 0.03 })
    } else {
        color(&preset.sidebar)
    };
    let elevated = if dark {
        surface.mix(Color::hex(0xffffff), 0.055)
    } else {
        surface
    };
    let contrast = (config.contrast as f32 - 50.0) / 100.0;
    let primary_button = if config.accent.is_some() { accent } else { ink };
    let secondary_alpha = (0.72 + contrast * 0.35).clamp(0.55, 0.88);
    let tertiary_alpha = (0.52 + contrast * 0.35).clamp(0.38, 0.72);
    let border_alpha = (if dark { 0.1 } else { 0.09 } + contrast * 0.2).clamp(0.05, 0.24);
    let hover = ink.alpha(if dark { 0.08 } else { 0.05 });
    let selected = ink.alpha(if dark { 0.13 } else { 0.085 });
    let link_tint = Color::hex(if dark { 0xffffff } else { 0x000000 });
    let add = color(&preset.diff_add);
    let del = color(&preset.diff_del);
    let button_text = readable_on(primary_button);

    let mut tokens = Tokens::from([
        ("bg-canvas", surface),
        ("bg-surface", elevated),
        ("bg-sidebar", sidebar),
        ("bg-settings-sidebar", sidebar),
        ("bg-hover", hover),
        ("bg-selected", selected),
        ("bg-sidebar-hover", hover),
        ("bg-sidebar-selected", selected),
        ("bg-code", surface.mix(ink, if dark { 0.06 } else { 0.045 })),
        ("bg-bubble", ink.alpha(0.055)),
        ("bg-input", elevated),
        ("bg-popover", elevated.alpha(0.96)),
        ("bg-context-bar", surface.mix(sidebar, 0.65)),
        ("border-subtle", ink.alpha(border_alpha * 0.55)),
        ("border", ink.alpha(border_alpha)),
        ("border-strong", ink.alpha(border_alpha * 1.7)),
        ("border-outline", ink.alpha(border_alpha * 1.8)),
        (
            "border-sidebar",
            if dark {
                Color::hex(0).alpha(0.42)
            } else {
                ink.alpha(border_alpha)
            },
        ),
        ("text-primary", ink),
        ("text-secondary", ink.alpha(secondary_alpha)),
        ("text-tertiary", ink.alpha(tertiary_alpha)),
        ("text-activity", ink.alpha(tertiary_alpha * 0.82)),
        ("sidebar-text", ink),
        ("sidebar-muted", ink.alpha(tertiary_alpha)),
        (
            "sidebar-row-highlight",
            ink.alpha(if dark { 0.1 } else { 0.08 }),
        ),
        ("blue-switch", accent),
        (
            "blue-link",
            accent.mix(link_tint, if dark { 0.15 } else { 0.12 }),
        ),
        (
            "badge-input-bg",
            accent.alpha(if dark { 0.22 } else { 0.12 }),
        ),
        (
            "badge-input-text",
            accent.mix(link_tint, if dark { 0.35 } else { 0.15 }),
        ),
        ("diff-add", add),
        ("diff-del", del),
        ("text-error", del),
        ("send-btn", primary_button),
        ("send-btn-disabled", surface.mix(ink, 0.22)),
        ("composer-primary", primary_button),
        ("composer-primary-text", button_text),
        ("text-on-dark", button_text),
        ("skeleton-base", surface.mix(ink, 0.07)),
        ("skeleton-shine", surface.mix(ink, 0.12)),
    ]);
    for (name, key) in [
        ("comment", "syntax-comment"),
        ("keyword", "syntax-keyword"),
        ("literal", "syntax-literal"),
        ("string", "syntax-string"),
        ("variable", "syntax-variable"),
        ("attribute", "syntax-attribute"),
        ("name", "syntax-name"),
    ] {
        if let Some(value) = preset.syntax.get(name) {
            tokens.insert(key, color(value));
        }
    }
    tokens
}
