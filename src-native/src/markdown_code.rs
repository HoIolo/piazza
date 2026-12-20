use cpui::Ui;

pub use crate::markdown_fade::FadeWindow;
pub use crate::markdown_inline::{
    InlineSpan, InlineStyle, render_inline, render_inline_styled, spans_char_len,
};
use crate::chat_ui::{code_block as code_card, state::UiState};

pub fn code_block(
    ui: &mut Ui<'_>,
    chat_ui: Option<&mut UiState>,
    lang: &str,
    code: &str,
    fade: Option<FadeWindow>,
) {
    code_card::render(ui, chat_ui, lang, code, fade);
}
