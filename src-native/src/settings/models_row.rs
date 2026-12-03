use cpui::{CursorIcon, IconName, Ui};
use serde_json::Value;

use super::{list_primitives, models_providers::ProviderAction};
use crate::{skin, skin_tokens::px};

pub(super) enum ModelRowAction {
    Edit,
    Delete,
}

pub(super) fn model_row(ui: &mut Ui<'_>, provider: &str, m: &Value) -> Option<ModelRowAction> {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let id = m["id"].as_str().unwrap_or("");
    let display = m["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(id);
    let ctx = format_tokens(m["contextWindow"].as_u64().unwrap_or(200_000));
    let out = format_tokens(m["maxTokens"].as_u64().unwrap_or(16_384));
    let reasoning = m["reasoning"].as_bool().unwrap_or(false);
    let image = m["input"]
        .as_array()
        .is_some_and(|a| a.iter().any(|v| v.as_str() == Some("image")));
    let mut act = None;
    ui.key((provider, id), |ui| {
        ui.row()
            .w_fill()
            .pl(layout.gutter)
            .pr(layout.medium)
            .py(layout.small)
            .gap(layout.medium)
            .items_center()
            .children(|ui| {
                ui.row()
                    .fill()
                    .gap(layout.small)
                    .items_center()
                    .children(|ui| {
                        ui.text(display)
                            .text_size(px("fs-nav"))
                            .text_color(colors.primary)
                            .truncate();
                        if display != id {
                            ui.text(id)
                                .mono()
                                .text_size(12.0)
                                .text_color(colors.tertiary)
                                .truncate();
                        }
                    });
                ui.row().gap(layout.tiny).items_center().children(|ui| {
                    cap_tag(ui, &format!("上下文 {ctx}"));
                    cap_tag(ui, &format!("输出 {out}"));
                    if reasoning {
                        cap_tag(ui, "推理");
                    }
                    if image {
                        cap_tag(ui, "图片");
                    }
                });
                ui.row().gap(layout.tiny).items_center().children(|ui| {
                    if list_primitives::icon_action(ui, IconName::Edit, "编辑模型", false) {
                        act = Some(ModelRowAction::Edit);
                    }
                    if list_primitives::icon_action(ui, IconName::Trash, "删除模型", true) {
                        act = Some(ModelRowAction::Delete);
                    }
                });
            });
    });
    act
}

pub(super) fn add_footer(ui: &mut Ui<'_>, key: &str) -> Option<ProviderAction> {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (_, btn) = ui
        .row()
        .w_fill()
        .h(36.0)
        .px(layout.gutter)
        .gap(layout.tiny)
        .items_center()
        .as_button("添加模型", None)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(IconName::Plus)
                .size(14)
                .text_color(colors.blue)
                .passive();
            ui.text("添加模型")
                .text_size(px("fs-desc"))
                .text_color(colors.blue);
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    btn.clicked()
        .then(|| ProviderAction::AddModel(key.to_owned()))
}

fn cap_tag(ui: &mut Ui<'_>, text: &str) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row()
        .px(8.0)
        .py(2.0)
        .rounded(skin::layout().item_radius)
        .bg(colors.hover)
        .children(|ui| {
            ui.text(text)
                .text_size(12.0)
                .text_color(colors.secondary)
                .no_shrink();
        });
}

fn format_tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{}M", n / 1_000_000)
    } else if n >= 1_000 {
        format!("{}k", n / 1_000)
    } else {
        n.to_string()
    }
}
