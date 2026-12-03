use cpui::{CursorIcon, IconName, Ui};

use super::{
    motion::ease, questionnaire_custom::small_icon_btn, questionnaire_parse::QuestionOption,
    state::UiState,
};
use crate::{skin, skin_tokens::fast_motion_factor};

pub fn render_head(
    ui: &mut Ui<'_>,
    title: &str,
    idx: usize,
    total: usize,
    go_to: &mut Option<usize>,
    dismiss: &mut bool,
) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.row()
        .w_fill()
        .pt(layout.gutter)
        .pr(layout.medium)
        .pb(layout.small)
        .pl(layout.gutter)
        .gap(layout.medium)
        .items_start()
        .children(|ui| {
            ui.text(title)
                .text_size(13.0)
                .font_medium()
                .text_color(colors.primary)
                .w_fill()
                .selectable();
            ui.row().gap(layout.tiny).items_center().children(|ui| {
                if total > 1 {
                    ui.row().gap(2.0).items_center().children(|ui| {
                        if small_icon_btn(ui, "qprev", IconName::ChevronLeft, idx > 0) {
                            *go_to = Some(idx - 1);
                        }
                        ui.text(format!("{} of {total}", idx + 1))
                            .text_size(12.0)
                            .text_color(colors.tertiary);
                        if small_icon_btn(ui, "qnext", IconName::ChevronRight, idx + 1 < total) {
                            *go_to = Some(idx + 1);
                        }
                    });
                }
                if small_icon_btn(ui, "qclose", IconName::Close, true) {
                    *dismiss = true;
                }
            });
        });
}

#[allow(clippy::too_many_arguments)]
pub fn render_option(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    req_id: &str,
    oi: usize,
    opt: &QuestionOption,
    multi: bool,
    checked: bool,
    active: bool,
) -> bool {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let hkey = format!("qopt:{req_id}:{oi}");
    let hovered = state.is_hovered(&hkey);
    let lit = active || checked;
    let go_alpha = ui.animate_curve(
        ("qopt-go", req_id, oi),
        f32::from(hovered || active),
        fast_motion_factor(),
        ease,
    );
    let (_, row) = ui
        .row()
        .w_fill()
        .min_h(32.0)
        .px(layout.small)
        .py(layout.tiny)
        .gap(layout.small)
        .items_center()
        .rounded(layout.surface)
        .when(active, |c| c.bg(colors.hover))
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            let (mbg, mbd, mfg) = if lit {
                (colors.primary, colors.primary, colors.surface)
            } else {
                (colors.hover, colors.border, colors.tertiary)
            };
            ui.row()
                .size(20.0, 20.0)
                .center()
                .rounded(4.0)
                .bg(mbg)
                .border(1, mbd)
                .children(|ui| {
                    let glyph = if multi && checked {
                        "✓".to_owned()
                    } else {
                        (oi + 1).to_string()
                    };
                    ui.text(glyph).text_size(12.0).font_medium().text_color(mfg);
                });
            ui.flow()
                .w_fill()
                .gap_x(layout.small)
                .gap_y(2.0)
                .items_baseline()
                .children(|ui| {
                    ui.row().gap(6.0).items_center().children(|ui| {
                        ui.text(&opt.label)
                            .text_size(13.0)
                            .font_medium()
                            .text_color(colors.primary);
                        if opt.recommended {
                            ui.row()
                                .h(18.0)
                                .px(6.0)
                                .center()
                                .rounded(5.0)
                                .bg(colors.hover)
                                .children(|ui| {
                                    ui.text("推荐").text_size(11.0).text_color(colors.secondary);
                                });
                        }
                    });
                    if let Some(desc) = &opt.description {
                        ui.text(desc).text_size(13.0).text_color(colors.tertiary);
                    }
                });
            ui.row()
                .size(15.0, 15.0)
                .center()
                .opacity(go_alpha)
                .children(|ui| {
                    ui.icon(IconName::ArrowRight)
                        .size(15)
                        .text_color(colors.tertiary)
                        .passive();
                });
        });
    state.track_hover(ui, row.rect(), hkey);
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    row.clicked()
}
