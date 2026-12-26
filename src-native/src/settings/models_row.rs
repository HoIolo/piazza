use cpui::Ui;
use serde_json::Value;

use super::{
    list_primitives,
    model_draft::{DEFAULT_CONTEXT, DEFAULT_OUTPUT},
    models_providers::ProviderAction,
};
use crate::{sidebar_icons::actions as icons, skin, skin_tokens::px};

pub(super) fn model_row(
    ui: &mut Ui<'_>,
    key: &str,
    index: usize,
    model: &Value,
) -> Option<ProviderAction> {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let id = model["id"].as_str().unwrap_or_default();
    let name = model["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(id);
    let ctx = tokens(model["contextWindow"].as_u64().unwrap_or(DEFAULT_CONTEXT));
    let out = tokens(model["maxTokens"].as_u64().unwrap_or(DEFAULT_OUTPUT));
    let mut action = None;
    ui.key(("model", index), |ui| {
        ui.row()
            .w_fill()
            .px(layout.gutter)
            .py(layout.medium)
            .gap(layout.medium)
            .items_center()
            .children(|ui| {
                ui.row()
                    .w(layout.nav_indent)
                    .center()
                    .children(|ui| super::brand_icons::model(ui, key, id, name));
                ui.column().fill().gap(layout.tiny).children(|ui| {
                    ui.row()
                        .w_fill()
                        .items_center()
                        .gap(layout.small)
                        .children(|ui| {
                            ui.text(name).text_size(px("fs-body")).truncate();
                            if model["reasoning"] == true {
                                list_primitives::badge(ui, "推理", true);
                            }
                            if model["input"]
                                .as_array()
                                .is_some_and(|a| a.iter().any(|v| v == "image"))
                            {
                                list_primitives::badge(ui, "图片", false);
                            }
                        });
                    let desc = if name == id {
                        format!("上下文 {ctx}  ·  输出 {out}")
                    } else {
                        format!("{id}  ·  上下文 {ctx}  ·  输出 {out}")
                    };
                    ui.text(desc)
                        .text_size(px("fs-desc"))
                        .text_color(colors.secondary)
                        .w_fill()
                        .truncate();
                });
                ui.row().gap(layout.tiny).items_center().children(|ui| {
                    if list_primitives::icon_action(ui, icons::EDIT, "编辑模型", false) {
                        action = Some(ProviderAction::EditModel(key.into(), index));
                    }
                    if list_primitives::icon_action(ui, icons::TRASH, "删除模型", true) {
                        action = Some(ProviderAction::Delete(key.into(), Some(index)));
                    }
                });
            });
    });
    action
}

fn tokens(n: u64) -> String {
    if n >= 1_000_000 && n.is_multiple_of(1_000_000) {
        format!("{}M", n / 1_000_000)
    } else if n >= 1_000 && n.is_multiple_of(1_000) {
        format!("{}k", n / 1_000)
    } else {
        n.to_string()
    }
}
