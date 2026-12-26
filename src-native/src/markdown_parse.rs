use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use crate::{
    chat_ui::markdown_table::TableStep,
    markdown_blocks::{ListMarker, MdBlock, ParseState},
};

pub(super) fn parse_blocks(source: &str) -> Vec<MdBlock> {
    let mut state = ParseState::default();
    let opts = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_TABLES;
    for event in Parser::new_ext(source, opts) {
        if let Some(step) = state.table.handle(&event) {
            match step {
                TableStep::Flush => state.flush(),
                TableStep::Emit(headers, rows) => {
                    state.blocks.push(MdBlock::Table { headers, rows });
                }
                TableStep::Continue => {}
            }
            continue;
        }
        match event {
            Event::Start(Tag::Heading { level, .. }) => state.heading = Some(level),
            Event::Start(Tag::BlockQuote(_)) => state.quote_depth += 1,
            Event::End(TagEnd::BlockQuote(_)) => {
                state.flush();
                state.quote_depth = state.quote_depth.saturating_sub(1);
            }
            Event::Start(Tag::Strong) => state.style.strong = true,
            Event::End(TagEnd::Strong) => state.style.strong = false,
            Event::Start(Tag::Emphasis) => state.style.italic = true,
            Event::End(TagEnd::Emphasis) => state.style.italic = false,
            Event::Start(Tag::Strikethrough) => state.style.strike = true,
            Event::End(TagEnd::Strikethrough) => state.style.strike = false,
            Event::Start(Tag::CodeBlock(kind)) => {
                state.flush();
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
                    let code = std::mem::take(&mut state.code_buf);
                    state.blocks.push(MdBlock::Code { lang, code });
                }
            }
            Event::Start(Tag::List(first)) => {
                state.flush();
                state.lists.push(first);
            }
            Event::End(TagEnd::List(_)) => {
                state.flush();
                state.lists.pop();
            }
            Event::Start(Tag::Item) => {
                state.flush();
                state.item_marker = Some(if let Some(Some(n)) = state.lists.last_mut() {
                    let cur = *n;
                    *n = n.saturating_add(1);
                    ListMarker::Ordered(cur)
                } else {
                    ListMarker::Bullet
                });
            }
            Event::TaskListMarker(done) => {
                state.item_marker = Some(ListMarker::Task(done));
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                if crate::markdown_media::is_allowed_link(&dest_url) {
                    state.image_src = Some(dest_url.into_string());
                    state.image_alt.clear();
                }
            }
            Event::End(TagEnd::Image) => {
                if let Some(src) = state.image_src.take() {
                    let alt = std::mem::take(&mut state.image_alt);
                    state.flush();
                    state.blocks.push(MdBlock::Image { alt, src });
                }
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                if crate::markdown_media::is_allowed_link(&dest_url) {
                    state.link_url = Some(dest_url.into_string());
                    state.link_label.clear();
                }
            }
            Event::End(TagEnd::Link) => {
                if let Some(url) = state.link_url.take() {
                    let label = if state.link_label.trim().is_empty() {
                        url.clone()
                    } else {
                        std::mem::take(&mut state.link_label)
                    };
                    state.push_link(label, url);
                }
            }
            Event::Code(v) => state.push_code(&v),
            Event::Text(v) | Event::InlineHtml(v) | Event::Html(v) => state.push_text(&v),
            Event::SoftBreak | Event::HardBreak => state.push_text("\n"),
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item) => state.flush(),
            Event::Rule => {
                state.flush();
                state.blocks.push(MdBlock::Rule);
            }
            _ => {}
        }
    }
    state.flush();
    state.blocks
}
