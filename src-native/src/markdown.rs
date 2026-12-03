use cpui::{Rect, Ui};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use crate::{
    chat_ui::state::UiState,
    markdown_blocks::ParseState,
    markdown_code::{InlineSpan, code_block},
    skin,
};

pub fn ui(ui: &mut Ui<'_>, source: &str) {
    ui_with_state(ui, None, source, false);
}

pub fn ui_with_state(
    ui: &mut Ui<'_>,
    mut chat_ui: Option<&mut UiState>,
    source: &str,
    caret: bool,
) {
    let mut state = ParseState::default();
    let opts = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_TABLES;
    ui.column().w_fill().gap(4.0).children(|ui| {
        for event in Parser::new_ext(source, opts) {
            if let Some(need_flush) = state.table.handle(ui, &event) {
                if need_flush {
                    state.flush(ui);
                }
                if matches!(event, Event::End(TagEnd::Table)) {
                    state.block_index += 1;
                }
                continue;
            }
            match event {
                Event::Start(Tag::Heading { level, .. }) => state.heading = Some(level),
                Event::Start(Tag::BlockQuote(_)) => state.quote_depth += 1,
                Event::End(TagEnd::BlockQuote(_)) => {
                    state.flush(ui);
                    state.quote_depth = state.quote_depth.saturating_sub(1);
                }
                Event::Start(Tag::Strong) => state.strong = true,
                Event::End(TagEnd::Strong) => state.strong = false,
                Event::Start(Tag::CodeBlock(kind)) => {
                    state.flush(ui);
                    state.code_lang = Some(match kind {
                        CodeBlockKind::Fenced(l) => {
                            l.split_whitespace().next().unwrap_or("").to_owned()
                        }
                        CodeBlockKind::Indented => String::new(),
                    });
                    state.code_buf.clear();
                }
                Event::End(TagEnd::CodeBlock) => {
                    if let Some(lang) = state.code_lang.take() {
                        let first = state.block_index == 0;
                        state.block_index += 1;
                        code_block(ui, chat_ui.as_deref_mut(), &lang, &state.code_buf, first);
                        state.code_buf.clear();
                    }
                }
                Event::Start(Tag::List(first)) => (state.flush(ui), state.lists.push(first)).1,
                Event::End(TagEnd::List(_)) => (state.flush(ui), state.lists.pop()).0,
                Event::Start(Tag::Item) => {
                    state.flush(ui);
                    state.item_prefix = Some(if let Some(Some(n)) = state.lists.last_mut() {
                        let s = format!("{n}.");
                        *n = n.saturating_add(1);
                        s
                    } else {
                        "•".to_owned()
                    });
                }
                Event::Start(Tag::Link { dest_url, .. }) => {
                    if url::Url::parse(&dest_url)
                        .is_ok_and(|u| matches!(u.scheme(), "https" | "http"))
                    {
                        (
                            state.link_url = Some(dest_url.into_string()),
                            state.link_label.clear(),
                        );
                    }
                }
                Event::End(TagEnd::Link) => {
                    if let Some(url) = state.link_url.take() {
                        let label = if state.link_label.trim().is_empty() {
                            url.clone()
                        } else {
                            std::mem::take(&mut state.link_label)
                        };
                        state.spans.push(InlineSpan::Link { label, url });
                    }
                }
                Event::Code(v) if state.table.in_cell => state.table.push(&v),
                Event::Code(v) => state.spans.push(InlineSpan::Code(v.into_string())),
                Event::Text(v) | Event::InlineHtml(v) | Event::Html(v) => state.push_text(&v),
                Event::TaskListMarker(done) => state.push_text(if done { "☑ " } else { "☐ " }),
                Event::SoftBreak | Event::HardBreak => state.push_text("\n"),
                Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item) => {
                    state.flush(ui)
                }
                Event::Rule => {
                    state.flush(ui);
                    let c = skin::palette(ui.theme().is_dark()).border_strong;
                    ui.row()
                        .w_fill()
                        .py(20.0)
                        .children(|ui| crate::chat_ui::divider(ui, c));
                }
                _ => {}
            }
        }
        state.flush(ui);
        if caret {
            let visible = crate::chat_ui::motion::caret_visible(ui);
            let fg = skin::palette(ui.theme().is_dark()).primary;
            ui.canvas(2.0, 15.0).passive().paint(move |p| {
                if visible {
                    p.rect(Rect::new(0.0, 0.0, 2.0, 15.0), fg);
                }
            });
        }
    });
}
