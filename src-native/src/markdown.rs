use cpui::Ui;
use std::rc::Rc;

use crate::{
    chat_ui::{state::UiState, types::ToolExec},
    markdown_blocks::{MdBlock, block_gap, render_block},
    markdown_code::FadeWindow,
};

#[path = "markdown_parse.rs"]
mod parse;
use parse::parse_blocks;

pub fn ui(ui: &mut Ui<'_>, source: &str) {
    ui_streaming(ui, None, None, source, false);
}

pub fn ui_streaming(
    ui: &mut Ui<'_>,
    chat_ui: Option<&mut UiState>,
    stream_key: Option<&str>,
    source: &str,
    streaming: bool,
) {
    ui_with_images(ui, chat_ui, stream_key, source, streaming, &[]);
}

pub fn ui_with_images(
    ui: &mut Ui<'_>,
    chat_ui: Option<&mut UiState>,
    stream_key: Option<&str>,
    source: &str,
    streaming: bool,
    reads: &[&ToolExec],
) {
    ui_with_images_in_width(ui, chat_ui, stream_key, source, streaming, reads, None);
}

pub fn ui_with_images_in_width(
    ui: &mut Ui<'_>,
    mut chat_ui: Option<&mut UiState>,
    stream_key: Option<&str>,
    source: &str,
    streaming: bool,
    reads: &[&ToolExec],
    width_hint: Option<f32>,
) {
    let (visible, mist_chars, tail_over) = match (chat_ui.as_deref_mut(), stream_key) {
        (Some(state), Some(key)) => {
            let frame = state
                .stream_reveal
                .advance(ui, key, source, streaming, false);
            (frame.text, frame.mist_chars, frame.tail_over)
        }
        _ => (source, 0.0, 0.0),
    };
    let blocks = if streaming || mist_chars > 0.001 {
        let stabilized = crate::markdown_stream::stabilize_streaming(visible);
        Rc::new(parse_blocks(&stabilized))
    } else if let Some(key) = stream_key {
        ui.local_mut(
            ("markdown", key),
            || (String::new(), Rc::new(Vec::new())),
            |cached| {
                if cached.0 != visible {
                    *cached = (visible.to_owned(), Rc::new(parse_blocks(visible)));
                }
                cached.1.clone()
            },
        )
    } else {
        Rc::new(parse_blocks(visible))
    };
    let global_fade = (mist_chars > 0.001).then(|| {
        let total: usize = blocks.iter().map(MdBlock::char_len).sum();
        let tip = (total as f32 - tail_over).max(0.0);
        FadeWindow {
            solid: tip - mist_chars,
            tip,
        }
    });
    ui.column().w_fill().min_w(0.0).gap(0.0).children(|ui| {
        let max_w = width_hint
            .filter(|&w| w > 1.0)
            .unwrap_or_else(|| ui.available_width())
            .max(120.0);
        let mut cursor = 0usize;
        for (idx, block) in blocks.iter().enumerate() {
            let len = block.char_len();
            let block_fade = global_fade.and_then(|g| {
                let end = (cursor + len) as f32;
                (end > g.solid || (len == 0 && (cursor as f32) >= g.solid))
                    .then(|| g.shifted(cursor))
            });
            let mt = block_gap(idx.checked_sub(1).and_then(|p| blocks.get(p)), block);
            if mt > 0.0 {
                ui.column().w_fill().min_w(0.0).pt(mt).children(|ui| {
                    render_block(ui, chat_ui.as_deref_mut(), block, max_w, block_fade, reads)
                });
            } else {
                render_block(ui, chat_ui.as_deref_mut(), block, max_w, block_fade, reads);
            }
            cursor += len;
        }
    });
}
