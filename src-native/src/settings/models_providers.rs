use cpui::Ui;
use serde_json::Value;
use std::collections::BTreeSet;

use super::{
    form_fields::API_OPTIONS, list_primitives, models_row::model_row, primitives, provider_header,
};
use crate::{chat_ui::motion::ease, sidebar_icons::actions as icons, skin, skin_tokens::px};

pub(super) enum ProviderAction {
    EditProvider(String),
    AddModel(String),
    EditModel(String, usize),
    Delete(String, Option<usize>),
}

fn endpoint(cfg: &Value) -> String {
    let Some(raw) = cfg["baseUrl"].as_str() else {
        return String::new();
    };
    let Ok(mut url) = url::Url::parse(raw) else {
        return String::new();
    };
    url.set_query(None);
    url.set_fragment(None);
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.as_str().trim_end_matches('/').to_owned()
}

fn provider_match(key: &str, cfg: &Value, q: &str) -> bool {
    q.is_empty()
        || [
            key,
            cfg["name"].as_str().unwrap_or(""),
            &endpoint(cfg),
            api_label(cfg),
        ]
        .iter()
        .any(|s| s.to_lowercase().contains(q))
}

fn model_match(m: &Value, q: &str) -> bool {
    ["name", "id"]
        .iter()
        .any(|k| m[k].as_str().is_some_and(|s| s.to_lowercase().contains(q)))
}

pub(super) fn matches(key: &str, cfg: &Value, q: &str) -> bool {
    provider_match(key, cfg, q)
        || cfg["models"]
            .as_array()
            .is_some_and(|ms| ms.iter().any(|m| model_match(m, q)))
}

pub(super) fn card(
    ui: &mut Ui<'_>,
    key: &str,
    cfg: &Value,
    q: &str,
    collapsed: &mut BTreeSet<String>,
    missing_auth: bool,
) -> Option<ProviderAction> {
    let (colors, layout) = (skin::palette(ui.theme().is_dark()), skin::layout());
    let name = cfg["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(key);
    let models = cfg["models"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let all = provider_match(key, cfg, q);
    let expanded = !collapsed.contains(key) || !q.is_empty();
    let mut action = None;
    ui.key(("custom", key), |ui| {
        ui.column()
            .w_fill()
            .rounded(layout.card)
            .border(1, colors.border)
            .bg(colors.surface)
            .children(|ui| {
                let toggle = !models.is_empty() && q.is_empty();
                let label = if expanded {
                    "收起模型列表"
                } else {
                    "展开模型列表"
                };
                let (clicked, ()) = provider_header::header(
                    ui,
                    label,
                    toggle.then_some(expanded),
                    |ui| {
                        super::brand_icons::tile(ui, key, name, expanded);
                        ui.column().fill().gap(layout.tiny).children(|ui| {
                            ui.row()
                                .w_fill()
                                .items_center()
                                .gap(layout.small)
                                .children(|ui| {
                                    ui.text(name)
                                        .font_medium()
                                        .text_size(px("fs-body"))
                                        .truncate();
                                    let count = if models.is_empty() {
                                        "未添加模型".to_owned()
                                    } else {
                                        format!("{} 个模型", models.len())
                                    };
                                    ui.text(count)
                                        .text_size(px("fs-code"))
                                        .text_color(colors.secondary)
                                        .no_shrink();
                                    if missing_auth {
                                        ui.text("缺少凭据")
                                            .text_size(px("fs-code"))
                                            .text_color(colors.orange_access)
                                            .no_shrink();
                                    }
                                    if toggle {
                                        provider_header::chevron(ui, expanded);
                                    }
                                });
                            let address = endpoint(cfg);
                            let api = api_label(cfg);
                            let desc = if address.is_empty() {
                                api.to_owned()
                            } else {
                                format!("{api}  ·  {address}")
                            };
                            ui.text(desc)
                                .text_size(px("fs-desc"))
                                .text_color(colors.secondary)
                                .w_fill()
                                .truncate();
                        });
                    },
                    |ui| {
                        if list_primitives::pill_button(ui, Some(icons::PLUS), "添加模型", false)
                        {
                            action = Some(ProviderAction::AddModel(key.into()));
                        }
                        ui.row().gap(layout.tiny).items_center().children(|ui| {
                            if list_primitives::icon_action(ui, icons::EDIT, "编辑服务商", false)
                            {
                                action = Some(ProviderAction::EditProvider(key.into()));
                            }
                            if list_primitives::icon_action(ui, icons::TRASH, "删除服务商", true)
                            {
                                action = Some(ProviderAction::Delete(key.into(), None));
                            }
                        });
                    },
                );
                if clicked && !collapsed.remove(key) {
                    collapsed.insert(key.to_owned());
                }
                ui.reveal_height(
                    "custom-models",
                    expanded && !models.is_empty(),
                    ease,
                    |ui| {
                        for (idx, m) in models
                            .iter()
                            .enumerate()
                            .filter(|(_, m)| all || model_match(m, q))
                        {
                            primitives::divider(ui);
                            if let Some(a) = model_row(ui, key, idx, m) {
                                action = Some(a);
                            }
                        }
                    },
                );
            });
    });
    action
}

fn api_label(cfg: &Value) -> &str {
    let value = cfg["api"].as_str().unwrap_or("默认协议");
    API_OPTIONS
        .iter()
        .find(|a| a.0 == value)
        .map_or(value, |a| a.1)
}
