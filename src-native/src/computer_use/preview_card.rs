use cpui::{Bitmap, CursorIcon, IconName, Ui};

use super::{
    model::ControlledWindow,
    preview_bar::{card_footer, icon_btn},
};
use crate::skin;

pub enum CardAction {
    BringToFront(u32),
    Focus(u32),
    Stop(u32),
}

pub fn render_card(
    ui: &mut Ui<'_>,
    win: &ControlledWindow,
    frame: Option<&Bitmap>,
    icon: Option<&Bitmap>,
    back_layer: bool,
) -> Option<CardAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut action = None;
    let (_, card) = ui
        .column()
        .w_fill()
        .h(256.0)
        .p(1.0)
        .rounded(layout.card)
        .bg(colors.surface)
        .border(1, colors.border_strong)
        .shadow(14, 4, colors.popover_shadow)
        .children_with_response(|ui| {
            card_header(ui, win, icon, &mut action);
            ui.row()
                .w_fill()
                .h(1.0)
                .bg(colors.hairline)
                .children(|_| {});
            viewport(ui, win, frame);
            ui.row()
                .w_fill()
                .h(1.0)
                .bg(colors.hairline)
                .children(|_| {});
            card_footer(ui, win);
        });
    if back_layer {
        if card.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if action.is_none() && card.clicked() {
            action = Some(CardAction::BringToFront(win.window_id));
        }
    }
    action
}

fn card_header(
    ui: &mut Ui<'_>,
    win: &ControlledWindow,
    icon: Option<&Bitmap>,
    action: &mut Option<CardAction>,
) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    ui.row()
        .w_fill()
        .h(34.0)
        .pl(layout.medium)
        .pr(layout.small)
        .gap(layout.small)
        .items_center()
        .children(|ui| {
            let dot = if win.active {
                colors.diff_del
            } else {
                colors.diff_add
            };
            ui.row()
                .size(7.0, 7.0)
                .rounded(999.0)
                .bg(dot)
                .children(|_| {});
            if let Some(bmp) = icon {
                ui.image(bmp).size(16.0, 16.0);
            } else {
                ui.icon(IconName::Monitor)
                    .size(14)
                    .text_color(colors.secondary)
                    .passive();
            }
            ui.row()
                .w_fill()
                .gap(layout.tiny)
                .items_baseline()
                .overflow_hidden()
                .children(|ui| {
                    ui.text(&win.app_name)
                        .text_size(12.0)
                        .font_semibold()
                        .text_color(colors.primary);
                    if !win.title.is_empty() {
                        ui.text(&win.title)
                            .text_size(11.0)
                            .text_color(colors.tertiary)
                            .truncate();
                    }
                });
            ui.row().gap(2.0).items_center().children(|ui| {
                if icon_btn(ui, IconName::ExternalLink, colors.secondary, colors.hover) {
                    *action = Some(CardAction::Focus(win.window_id));
                }
                if icon_btn(ui, IconName::Close, colors.diff_del, colors.hover) {
                    *action = Some(CardAction::Stop(win.window_id));
                }
            });
        });
}

fn viewport(ui: &mut Ui<'_>, win: &ControlledWindow, frame: Option<&Bitmap>) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row()
        .w_fill()
        .h(188.0)
        .center()
        .overflow_hidden()
        .children(|ui| {
            if let Some(bmp) = frame {
                let (w, h) = bmp.size();
                let (bw, bh) = (w.max(1) as f32, h.max(1) as f32);
                let scale = (302.0 / bw).min(188.0 / bh);
                ui.image(bmp)
                    .size((bw * scale).round(), (bh * scale).round());
            } else {
                ui.column().items_center().gap(4.0).p(16.0).children(|ui| {
                    ui.icon(IconName::Monitor)
                        .size(18)
                        .text_color(colors.tertiary)
                        .passive();
                    let msg = if win.stream_error.is_some() {
                        "需「屏幕录制」权限以显示实时画面"
                    } else {
                        "正在连接画面流…"
                    };
                    ui.text(msg).text_size(12.0).text_color(colors.tertiary);
                });
            }
        });
}
