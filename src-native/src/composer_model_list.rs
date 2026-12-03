use cpui::{CursorIcon, IconName, Ui};

use crate::{
    chat::Chat,
    protocol::Model,
    sidebar_menu_ui::{menu_item, menu_sep},
    skin,
};

pub fn model_list_pane(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    can_back: bool,
    chosen: &mut Option<Model>,
    refresh: &mut bool,
) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.column().w_fill().gap(2.0).children(|ui| {
        if can_back {
            let (_, back) = ui
                .row()
                .w_fill()
                .h(32.0)
                .px(layout.small)
                .gap(layout.tiny)
                .rounded(layout.item_radius)
                .items_center()
                .hover(|s| s.bg(colors.hover))
                .children_with_response(|ui| {
                    ui.icon(IconName::ArrowLeft)
                        .size(14)
                        .text_color(colors.secondary)
                        .passive();
                    ui.text("返回").text_size(13.0).text_color(colors.secondary);
                });
            if back.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if back.clicked() {
                chat.picker_models_view = false;
            }
        }
        ui.scroll().w_fill().max_h(300.0).children(|ui| {
            for (_, model) in &chat.models {
                let active = chat.model.as_ref() == Some(model);
                let (_, item) = ui
                    .row()
                    .w_fill()
                    .px(layout.small)
                    .py(5.0)
                    .gap(6.0)
                    .rounded(layout.item_radius)
                    .items_center()
                    .hover(|s| s.bg(colors.hover))
                    .children_with_response(|ui| {
                        ui.column().fill().gap(1.0).children(|ui| {
                            ui.text(model.display_name())
                                .text_size(14.0)
                                .text_color(colors.primary)
                                .truncate()
                                .w_fill();
                            ui.text(&model.provider)
                                .text_size(12.0)
                                .text_color(colors.tertiary)
                                .truncate()
                                .w_fill();
                        });
                        if active {
                            ui.icon(IconName::Check)
                                .size(15)
                                .text_color(colors.primary)
                                .passive();
                        }
                    });
                if item.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if item.clicked() {
                    *chosen = Some(model.clone());
                }
            }
        });
        menu_sep(ui);
        if menu_item(ui, IconName::Refresh, "刷新模型列表", None, false).clicked() {
            *refresh = true;
        }
    });
}
