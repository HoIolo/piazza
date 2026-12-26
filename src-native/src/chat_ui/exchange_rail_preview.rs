use cpui::{CursorIcon, Font, Place, Rect, Ui};

use super::{
    attachments::split_prompt_attachments, exchange::Exchange, exchange_tools::effective_segments,
};
use crate::skin;

const CARD_WIDTH: f32 = 320.0;
const ANSWER_SIZE: f32 = 13.0;
const ANSWER_LINES: usize = 3;
const LINE_GAP: f32 = 3.0;

#[derive(Clone, Copy)]
pub struct PreviewHit {
    pub rect: Rect,
    pub clicked: bool,
}

pub fn render(
    ui: &mut Ui<'_>,
    exchange: &Exchange,
    stage: Rect,
    pos: (f32, f32),
    alpha: f32,
    interactive: bool,
) -> PreviewHit {
    let (colors, layout) = (skin::palette(ui.theme().is_dark()), skin::layout());
    let pad = layout.gutter + layout.tiny;
    let content_w = (CARD_WIDTH - 2.0 * pad - 2.0).max(40.0);
    let question = exchange
        .user
        .as_ref()
        .map(|u| split_prompt_attachments(&u.text).0)
        .filter(|q| !q.trim().is_empty())
        .unwrap_or_else(|| "（无提问）".into());
    let raw = exchange
        .final_msg
        .as_ref()
        .map(answer_preview)
        .unwrap_or_default();
    let lines = clamp_lines(ui, &raw, content_w, ANSWER_SIZE, ANSWER_LINES);
    let est_h = estimate_height(ui, pad, layout.medium, lines.len());
    let card_y = (pos.1 - 44.0).clamp(stage.y, (stage.y + stage.h - est_h).max(stage.y));
    let place = Place::Exact(pos.0, card_y);
    let overlay = if interactive {
        ui.overlay(place)
    } else {
        ui.passive_overlay(place)
    };
    let (_, resp) = overlay
        .occludes_native()
        .w(CARD_WIDTH)
        .p(pad)
        .rounded(layout.palette_radius)
        .opacity(alpha)
        .offset(-layout.tiny * (1.0 - alpha), 0.0)
        .bg(colors.surface)
        .shadow(40, 12, colors.popover_shadow)
        .children_with_response(|ui| {
            ui.text(question)
                .text_size(14.0)
                .font_medium()
                .text_color(colors.primary)
                .truncate()
                .w_fill();
            if !lines.is_empty() {
                ui.column()
                    .pt(layout.medium)
                    .gap(LINE_GAP)
                    .w_fill()
                    .children(|ui| {
                        for line in &lines {
                            ui.text(line)
                                .text_size(ANSWER_SIZE)
                                .text_color(colors.tertiary)
                                .w_fill();
                        }
                    });
            }
        });
    let rect = if resp.rect().w > 0.0 {
        resp.rect()
    } else {
        Rect::new(pos.0, card_y, CARD_WIDTH, est_h)
    };
    if interactive && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    PreviewHit {
        rect,
        clicked: interactive && resp.clicked(),
    }
}

fn estimate_height(ui: &Ui<'_>, pad: f32, gap: f32, n: usize) -> f32 {
    let a_h = if n == 0 {
        0.0
    } else {
        gap + n as f32 * ui.line_height(ANSWER_SIZE) + n.saturating_sub(1) as f32 * LINE_GAP
    };
    2.0 * pad + ui.line_height(14.0) + a_h
}

fn answer_preview(message: &super::types::Message) -> String {
    effective_segments(message)
        .iter()
        .filter(|s| s.kind == "text")
        .flat_map(|s| s.text.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(240)
        .collect()
}

pub(super) fn clamp_lines(
    ui: &Ui<'_>,
    text: &str,
    max_w: f32,
    size: f32,
    max_lines: usize,
) -> Vec<String> {
    let font = Font::ui(size);
    let (mut lines, mut rest) = (Vec::new(), text.trim());
    while !rest.is_empty() && lines.len() < max_lines {
        if ui.text_width(font, rest) <= max_w {
            lines.push(rest.to_string());
            break;
        }
        if lines.len() + 1 == max_lines {
            let cut = fit_chars(ui, font, rest, (max_w - ui.text_width(font, "…")).max(0.0));
            lines.push(format!("{}…", rest[..cut].trim_end()));
            break;
        }
        let first = rest.chars().next().map_or(0, char::len_utf8);
        let mut cut = fit_chars(ui, font, rest, max_w).max(first);
        if rest[cut..].starts_with(|c: char| c.is_ascii_alphanumeric())
            && let Some(sp) = rest[..cut].rfind(' ')
            && sp > 0
        {
            cut = sp;
        }
        lines.push(rest[..cut].trim_end().to_string());
        rest = rest[cut..].trim_start();
    }
    lines
}

fn fit_chars(ui: &Ui<'_>, font: Font, text: &str, max_w: f32) -> usize {
    let mut end = 0;
    for (idx, ch) in text.char_indices() {
        let next = idx + ch.len_utf8();
        if ui.text_width(font, &text[..next]) > max_w {
            break;
        }
        end = next;
    }
    end
}
