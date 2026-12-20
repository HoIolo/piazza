use crate::sidebar_icons::actions as icons;
use cpui::Ui;
use serde_json::Value;

use super::{
    list_primitives,
    models_row::{ModelRowAction, add_footer, model_row},
    primitives,
};
use crate::{skin, skin_tokens::px};

pub(super) enum ProviderAction {
    EditProvider(String),
    DeleteProvider(String),
    AddModel(String),
    EditModel(String, usize),
    DeleteModel(String, usize),
}

pub(super) fn render(ui: &mut Ui<'_>, doc: &Value) -> Option<ProviderAction> {
    let (colors, layout) = (skin::palette(ui.theme().is_dark()), skin::layout());
    let providers = doc.get("providers").and_then(Value::as_object);
    if providers.is_none_or(|p| p.is_empty()) {
        ui.row().py(layout.gutter).children(|ui| {
            ui.text("还没有自定义服务商，点击「添加自定义服务商」开始配置。")
                .text_size(px("fs-desc"))
                .text_color(colors.secondary);
        });
        return None;
    }
    let mut action = None;
    for (key, cfg) in providers.unwrap() {
        let name = cfg["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(key);
        let base_url = cfg["baseUrl"].as_str().unwrap_or("");
        let api = api_label(cfg["api"].as_str());
        primitives::card(ui, None, |ui| {
            list_primitives::list_row(
                ui,
                |ui| {
                    ui.row().gap(layout.small).items_center().children(|ui| {
                        ui.text(name)
                            .text_size(px("fs-body"))
                            .text_color(colors.primary)
                            .truncate();
                        if name != key {
                            ui.text(key)
                                .mono()
                                .text_size(px("fs-code"))
                                .text_color(colors.secondary);
                        }
                    });
                    ui.row()
                        .gap(layout.small)
                        .items_center()
                        .w_fill()
                        .children(|ui| {
                            ui.text(api)
                                .text_size(px("fs-desc"))
                                .text_color(colors.secondary)
                                .no_shrink();
                            if !base_url.is_empty() {
                                ui.text(base_url)
                                    .mono()
                                    .text_size(px("fs-code"))
                                    .text_color(colors.secondary)
                                    .truncate()
                                    .w_fill();
                            }
                        });
                },
                |ui| {
                    if list_primitives::icon_action(ui, icons::EDIT, "编辑 Provider", false) {
                        action = Some(ProviderAction::EditProvider(key.clone()));
                    }
                    if list_primitives::icon_action(ui, icons::TRASH, "删除服务商", true) {
                        action = Some(ProviderAction::DeleteProvider(key.clone()));
                    }
                },
            );
            primitives::divider(ui);
            let models = cfg.get("models").and_then(Value::as_array);
            if models.is_none_or(|m| m.is_empty()) {
                ui.row().p(layout.gutter).children(|ui| {
                    ui.text("还没有模型")
                        .text_size(px("fs-desc"))
                        .text_color(colors.secondary);
                });
            } else if let Some(list) = models {
                for (idx, m) in list.iter().enumerate() {
                    if idx > 0 {
                        primitives::divider(ui);
                    }
                    match model_row(ui, key, m) {
                        Some(ModelRowAction::Edit) => {
                            action = Some(ProviderAction::EditModel(key.clone(), idx));
                        }
                        Some(ModelRowAction::Delete) => {
                            action = Some(ProviderAction::DeleteModel(key.clone(), idx));
                        }
                        None => {}
                    }
                }
            }
            primitives::divider(ui);
            if let Some(added) = add_footer(ui, key) {
                action = Some(added);
            }
        });
    }
    action
}

fn api_label(api: Option<&str>) -> &'static str {
    match api {
        Some("anthropic-messages") => "Anthropic Messages",
        Some("openai-responses") => "OpenAI Responses",
        Some("google-generative-ai") => "Google Gemini",
        _ => "OpenAI Completions",
    }
}
