use cpui::Ui;

use crate::{skin, skin_tokens::px};

pub const API_OPTIONS: [(&str, &str); 4] = [
    ("openai-completions", "OpenAI Completions"),
    ("anthropic-messages", "Anthropic Messages"),
    ("openai-responses", "OpenAI Responses"),
    ("google-generative-ai", "Google Gemini"),
];

pub fn field(ui: &mut Ui<'_>, label: &str, hint: Option<&str>, control: impl FnOnce(&mut Ui<'_>)) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.column().w_fill().gap(5.0).children(|ui| {
        ui.text(label)
            .text_size(px("fs-desc"))
            .font_medium()
            .text_color(colors.primary);
        control(ui);
        if let Some(h) = hint {
            ui.text(h)
                .text_size(px("fs-code"))
                .text_color(colors.tertiary)
                .w_fill();
        }
    });
}

pub fn inline_field(ui: &mut Ui<'_>, label: &str, control: impl FnOnce(&mut Ui<'_>)) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row().w_fill().items_center().children(|ui| {
        ui.text(label)
            .text_size(px("fs-desc"))
            .font_medium()
            .text_color(colors.primary);
        ui.spacer();
        control(ui);
    });
}

/// Standard modal dialog footer: optional error line + right-aligned Cancel / Save buttons.
/// Returns `Some(true)` on confirm, `Some(false)` on cancel.
pub fn footer(ui: &mut Ui<'_>, error: Option<&str>, confirm: &str) -> Option<bool> {
    let colors = skin::palette(ui.theme().is_dark());
    if let Some(err) = error {
        ui.text(err)
            .text_size(px("fs-desc"))
            .text_color(colors.diff_del)
            .w_fill();
    }
    ui.row()
        .w_fill()
        .pt(6.0)
        .justify_end()
        .gap(skin::layout().small)
        .children(|ui| {
            let cancel = ui.button("取消").outline().small().clicked();
            let save = ui.button(confirm).primary().small().clicked();
            save.then_some(true).or(cancel.then_some(false))
        })
}
