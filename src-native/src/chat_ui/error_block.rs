use cpui::{CursorIcon, Ui};

use super::{
    error_text::describe_error, motion, state::UiState, status_line::rotating_chevron,
    tool_icons::draw_alert,
};
use crate::{skin, skin_tokens::px};

/// One disclosure per failure, shared by live turns and restored sessions.
pub fn render(ui: &mut Ui<'_>, state: &mut UiState, key: &str, text: &str, repeats: usize) {
    let raw = text;
    if raw.trim().is_empty() {
        return;
    }
    let l = skin::layout();
    let c = skin::palette(ui.theme().is_dark());
    let desc = describe_error(raw);
    let expandable = desc.detail.is_some();
    let open = expandable && state.expanded_errors.contains(key);
    let count = (repeats > 0).then(|| format!("已尝试 {} 次", repeats + 1));
    let progress = ui.animate_curve(("error-open", key), f32::from(open), 1.0, motion::ease);
    let mut toggle = false;
    ui.column()
        .w_fill()
        .rounded(l.row_radius)
        .bg(c.danger_text.alpha(0.045))
        .border(1, c.danger_text.alpha(0.12))
        .children(|ui| {
            let (_, header) = ui
                .row()
                .w_fill()
                .px(l.medium)
                .py(l.small)
                .items_center()
                .gap(l.small)
                .rounded(l.row_radius)
                .when(expandable, |s| {
                    s.as_button(
                        [
                            Some(desc.title.as_str()),
                            count.as_deref(),
                            Some(if open {
                                "收起错误详情"
                            } else {
                                "展开错误详情"
                            }),
                        ]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join("，"),
                        Some(open),
                    )
                    .hover(|h| h.bg(c.danger_text.alpha(0.055)))
                })
                .children_with_response(|ui| {
                    draw_alert(ui, px("fs-section"), c.danger_text);
                    ui.column().fill().gap(l.tiny).children(|ui| {
                        ui.row()
                            .w_fill()
                            .items_center()
                            .gap(l.small)
                            .children(|ui| {
                                ui.text(&desc.title)
                                    .font_medium()
                                    .text_size(px("fs-body"))
                                    .text_color(c.primary)
                                    .w_fill()
                                    .when(!expandable, |s| s.selectable());
                                if let Some(count) = &count {
                                    ui.text(count)
                                        .text_size(px("fs-code"))
                                        .text_color(c.secondary)
                                        .no_shrink();
                                }
                            });
                    });
                    if expandable {
                        ui.row().items_center().gap(l.tiny).children(|ui| {
                            ui.text(if open { "收起" } else { "详情" })
                                .text_size(px("fs-desc"))
                                .text_color(c.secondary)
                                .no_shrink();
                            rotating_chevron(
                                ui,
                                px("fs-desc"),
                                progress * std::f32::consts::FRAC_PI_2,
                                c.secondary,
                            );
                        });
                    }
                });
            if expandable && header.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            toggle |= expandable && header.clicked();
            ui.reveal_height(("error-details", key), open, motion::ease, |ui| {
                ui.column()
                    .w_fill()
                    .px(l.medium)
                    .pb(l.medium)
                    .opacity(progress)
                    .children(|ui| {
                        ui.scroll()
                            .w_fill()
                            .max_h(px("chat-error-detail-max-h"))
                            .bg(c.surface)
                            .rounded(l.item_radius)
                            .p(l.small)
                            .children(|ui| {
                                ui.text(raw)
                                    .mono()
                                    .w_fill()
                                    .text_size(px("fs-code"))
                                    .text_color(c.secondary)
                                    .selectable();
                            });
                    });
            });
        });
    if toggle && !state.expanded_errors.remove(key) {
        state.expanded_errors.insert(key.to_owned());
    }
}
