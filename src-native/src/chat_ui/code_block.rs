use std::hash::{DefaultHasher, Hash, Hasher};

use cpui::{Color, CursorIcon, IconName, Rect, Sizing, Stroke, Ui};

use crate::{chat_ui::state::UiState, markdown_fade::FadeWindow, markdown_syntax, skin};

/// Sculptural two-zone code card: crisp header bar, hairline divider, calm recessed surface.
pub fn render(
    ui: &mut Ui<'_>,
    chat_ui: Option<&mut UiState>,
    lang: &str,
    code: &str,
    fade: Option<FadeWindow>,
) {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let trimmed = code.trim_end_matches('\n');
    let mut hasher = DefaultHasher::new();
    lang.hash(&mut hasher);
    trimmed.hash(&mut hasher);
    let block_hash = hasher.finish();
    let wrapped = chat_ui
        .as_deref()
        .is_some_and(|s| s.wrapped_code.contains(&block_hash));
    let copy_key = format!("code:{block_hash}");
    let copied = chat_ui.as_deref().is_some_and(|s| s.is_copied(&copy_key));
    let (mut toggle_wrap, mut did_copy) = (false, false);
    let card_alpha = fade.map_or(1.0, |f| f.element_opacity(0.0));
    let body_bg = if dark {
        Color::hex(0x14171f)
    } else {
        Color::hex(0xf8f9fc)
    };
    let border = if dark {
        Color::hex(0xffffff).alpha(0.09 * card_alpha)
    } else {
        Color::hex(0x0f172a).alpha(0.09 * card_alpha)
    };
    let divider = if dark {
        Color::hex(0xffffff).alpha(0.07 * card_alpha)
    } else {
        Color::hex(0x0f172a).alpha(0.065 * card_alpha)
    };
    let dot_col = colors.tertiary.alpha(0.65 * card_alpha);

    ui.column()
        .w_fill()
        .rounded(12.0)
        .border(1, border)
        .bg(body_bg.alpha(body_bg.a * card_alpha))
        .when(!dark, |c| c.shadow_sm())
        .children(|ui| {
            ui.row()
                .w_fill()
                .min_h(34.0)
                .pl(14.0)
                .pr(layout.small)
                .py(4.0)
                .items_center()
                .gap(7.0)
                .children(|ui| {
                    if !lang.is_empty() {
                        ui.canvas(6.0, 6.0).passive().paint(move |p| {
                            p.rounded(Rect::new(0.0, 0.0, 6.0, 6.0), 3.0, dot_col);
                        });
                        ui.text(lang)
                            .mono()
                            .text_size(12.0)
                            .font_medium()
                            .text_color(colors.secondary);
                    }
                    ui.spacer();
                    ui.row().gap(2.0).items_center().children(|ui| {
                        let wfg = if wrapped {
                            colors.primary
                        } else {
                            colors.tertiary
                        };
                        let (_, wbtn) = ui
                            .row()
                            .h(26.0)
                            .px(layout.small)
                            .center()
                            .rounded(layout.item_radius)
                            .when(wrapped, |c| c.bg(colors.hover))
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| draw_wrap_icon(ui, 13.5, wfg));
                        if wbtn.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        toggle_wrap = wbtn.clicked();
                        let icon = if copied {
                            IconName::Check
                        } else {
                            IconName::Copy
                        };
                        let label = if copied { "已复制" } else { "复制" };
                        let (_, cbtn) = ui
                            .row()
                            .h(26.0)
                            .px(layout.small)
                            .gap(layout.tiny)
                            .items_center()
                            .rounded(layout.item_radius)
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                ui.icon(icon).size(13).text_color(colors.tertiary).passive();
                                ui.text(label).text_size(12.0).text_color(colors.tertiary);
                            });
                        if cbtn.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if cbtn.clicked() {
                            ui.copy_text(trimmed);
                            did_copy = true;
                        }
                    });
                });
            ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
                p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), divider);
            });
            if wrapped {
                ui.column()
                    .w_fill()
                    .px(16.0)
                    .pt(12.0)
                    .pb(14.0)
                    .children(|ui| markdown_syntax::render_code(ui, trimmed, true, fade));
            } else {
                ui.scroll()
                    .flex_row()
                    .w_fill()
                    .px(16.0)
                    .pt(12.0)
                    .pb(14.0)
                    .children(|ui| markdown_syntax::render_code(ui, trimmed, false, fade));
            }
        });
    if let Some(s) = chat_ui {
        if toggle_wrap && !s.wrapped_code.remove(&block_hash) {
            s.wrapped_code.insert(block_hash);
        }
        if did_copy {
            s.mark_copied(copy_key);
        }
    }
}

fn draw_wrap_icon(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let s = size / 14.0;
        let shapes = [
            Stroke::Line(2.0 * s, 3.0 * s, 12.0 * s, 3.0 * s),
            Stroke::Line(2.0 * s, 7.0 * s, 10.5 * s, 7.0 * s),
            Stroke::Line(10.5 * s, 7.0 * s, 10.5 * s, 11.0 * s),
            Stroke::Line(10.5 * s, 11.0 * s, 7.5 * s, 11.0 * s),
            Stroke::Line(8.8 * s, 9.7 * s, 7.5 * s, 11.0 * s),
            Stroke::Line(8.8 * s, 12.3 * s, 7.5 * s, 11.0 * s),
            Stroke::Line(2.0 * s, 11.0 * s, 5.2 * s, 11.0 * s),
        ];
        p.strokes(&shapes, 1.2 * s, color);
    });
}
