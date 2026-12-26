use cpui::Theme;

use crate::{
    skin::palette,
    skin_tokens::{layout, px, token},
};

#[cfg(test)]
pub fn theme(dark: bool) -> Theme {
    theme_with_scale(dark, 14.0)
}

pub fn theme_with_scale(dark: bool, font_size: f32) -> Theme {
    let base = if dark { Theme::dark() } else { Theme::light() };
    let tokens = palette(dark);
    let selected = tokens.sidebar_highlight;
    let motion = token("dur-base", false)
        .trim_end_matches("ms")
        .parse::<f32>()
        .expect("ms")
        / 1000.0;
    Theme {
        dark_mode: Some(dark),
        background: tokens.window_bg,
        foreground: tokens.primary,
        surface: tokens.surface,
        muted: tokens.sidebar.mix(selected.alpha(1.0), selected.a),
        muted_foreground: tokens.secondary,
        accent_foreground: tokens.composer_primary_text,
        border: tokens.border,
        border_strong: tokens.border_strong,
        switch_on: tokens.blue,
        ring: tokens.blue.alpha(if dark { 0.32 } else { 0.20 }),
        font_size_title: px("fs-hero"),
        font_size_heading: px("fs-section"),
        radius: px("r-item"),
        radius_sm: px("r-tree"),
        row_height: layout().nav_row,
        motion: if reduced_motion() { 0.0 } else { motion },
        ..base
            .with_font_size(font_size)
            .with_accent(tokens.composer_primary)
    }
}

pub fn font_size(value: &str) -> f32 {
    match value {
        "compact" => 13.0,
        "large" => 15.0,
        _ => 14.0,
    }
}

#[cfg(target_os = "windows")]
fn reduced_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    use windows_sys::core::BOOL;
    let mut enabled: BOOL = 1;
    // SPI_GETCLIENTAREAANIMATION writes a BOOL to the provided buffer.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut BOOL).cast(),
            0,
        )
    };
    result != 0 && enabled == 0
}

#[cfg(target_os = "macos")]
fn reduced_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn reduced_motion() -> bool {
    false
}
