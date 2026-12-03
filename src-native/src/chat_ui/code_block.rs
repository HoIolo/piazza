use std::hash::{DefaultHasher, Hash, Hasher};

use cpui::{CursorIcon, IconName, Stroke, Ui};

use crate::{chat_ui::state::UiState, markdown_syntax, skin};

/// Exact React `CodeBlock.tsx`: 20px radius, 40px header (language + wrap toggle + copy feedback).
pub fn render(
    ui: &mut Ui<'_>,
    mut chat_ui: Option<&mut UiState>,
    lang: &str,
    code: &str,
    is_first: bool,
) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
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
    let mt = if is_first { 0.0 } else { 12.0 };
    ui.column().w_fill().pt(mt).pb(12.0).children(|ui| {
        ui.column()
            .w_fill()
            .rounded(layout.code_radius)
            .border(1, colors.border_subtle)
            .bg(colors.code)
            .children(|ui| {
                ui.row()
                    .w_fill()
                    .min_h(40.0)
                    .pl(layout.gutter)
                    .pr(layout.small)
                    .py(layout.tiny)
                    .items_center()
                    .children(|ui| {
                        if !lang.is_empty() {
                            ui.text(lang).text_size(13.0).text_color(colors.tertiary);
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
                                .h(28.0)
                                .px(layout.small)
                                .center()
                                .rounded(layout.item_radius)
                                .when(wrapped, |c| c.bg(colors.hover))
                                .hover(|s| s.bg(colors.hover))
                                .children_with_response(|ui| draw_wrap_icon(ui, 14.0, wfg));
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
                                .h(28.0)
                                .px(layout.small)
                                .gap(layout.tiny)
                                .items_center()
                                .rounded(layout.item_radius)
                                .hover(|s| s.bg(colors.hover))
                                .children_with_response(|ui| {
                                    ui.icon(icon).size(14).text_color(colors.tertiary).passive();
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
                ui.column()
                    .w_fill()
                    .px(layout.gutter)
                    .pb(layout.medium)
                    .children(|ui| markdown_syntax::render_code(ui, trimmed, wrapped));
            });
    });
    if let Some(s) = chat_ui.as_deref_mut() {
        if toggle_wrap && !s.wrapped_code.remove(&block_hash) {
            s.wrapped_code.insert(block_hash);
        }
        if did_copy {
            s.mark_copied(copy_key);
        }
    }
}

fn draw_wrap_icon(ui: &mut Ui<'_>, size: f32, color: cpui::Color) {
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
