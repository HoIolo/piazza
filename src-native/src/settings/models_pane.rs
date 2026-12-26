use std::collections::BTreeSet;

use cpui::{IconName, Ui};
use serde_json::Value;

use super::{
    accounts::Accounts,
    list_primitives,
    model_dialog::{self, ModelDialog},
    model_store,
    models_providers::{self, ProviderAction},
    provider_dialog::{self, ProviderDialog},
};
use crate::{chat_ui::motion, config, skin, skin_tokens::px};

const REMOVE: &str = "settings-remove";

#[cfg(test)]
#[path = "models_tests.rs"]
mod tests;

#[derive(Default)]
pub(super) struct ModelsPane {
    accounts: Accounts,
    query: String,
    doc: Option<Result<Value, String>>,
    collapsed: BTreeSet<String>,
    provider_dialog: ProviderDialog,
    model_dialog: ModelDialog,
    removal: Option<(String, Option<usize>, String)>,
}

impl ModelsPane {
    pub(super) fn catalog_header(&mut self, ui: &mut Ui<'_>) {
        self.accounts.rpc.catalog_header(ui);
    }

    #[cfg(test)]
    pub(super) fn preview_providers(&mut self) {
        self.accounts.rpc.loaded = true;
        self.accounts.rpc.worker = Some(crate::worker::Worker::recording().0);
        self.accounts.rpc.providers = serde_json::from_value(serde_json::json!([
            {"id":"openai-codex","name":"OpenAI Codex","methods":[{"type":"oauth","label":"ChatGPT"}],
                "catalog":[{"id":"gpt-5","name":"GPT-5"},{"id":"gpt-5-mini","name":"GPT-5 mini"}]},
            {"id":"anthropic","name":"Anthropic","methods":[{"type":"oauth","label":"Claude"},{"type":"api_key","label":"API Key"}],
                "catalog":[{"id":"claude-sonnet","name":"Claude Sonnet"},{"id":"claude-opus","name":"Claude Opus"}]},
            {"id":"google","name":"Google","methods":[{"type":"api_key","label":"Gemini API key"}],
                "catalog":[{"id":"gemini-pro","name":"Gemini Pro"}]}
        ])).unwrap();
    }

    pub(super) fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        let layout = skin::layout();
        let colors = skin::palette(ui.theme().is_dark());
        let account_changed = self.accounts.poll(ui);
        let mut changed = false;
        let loaded = self.doc.get_or_insert_with(model_store::load);
        let mut reload = false;
        ui.column().w_fill().gap(layout.large).children(|ui| {
            ui.row()
                .w_fill()
                .gap(layout.medium)
                .items_center()
                .children(|ui| {
                    list_primitives::search_box(
                        ui,
                        &mut self.query,
                        "搜索服务商、模型名称或 ID",
                        None,
                    );
                    if ui
                        .button("添加自定义服务商")
                        .icon(IconName::Plus)
                        .primary()
                        .disabled(loaded.is_err())
                        .clicked()
                    {
                        self.accounts.rpc.clear_discovery();
                        self.provider_dialog.open_new(ui);
                    }
                });
            let q = self.query.trim().to_lowercase();
            let mut action = None;
            let providers = loaded
                .as_ref()
                .ok()
                .and_then(|v| v["providers"].as_object());
            let stored = self.accounts.has_stored(&q, providers);
            let custom = providers
                .into_iter()
                .flatten()
                .filter(|(key, cfg)| models_providers::matches(key, cfg, &q))
                .collect::<Vec<_>>();
            if let Err(error) = loaded.as_ref() {
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(layout.medium)
                    .children(|ui| {
                        ui.text(error).w_fill().text_color(colors.error);
                        reload = ui.button("重新加载").outline().clicked();
                    });
            }
            if stored || !custom.is_empty() {
                motion::rise_in(ui, "configured", |ui| {
                    ui.column().w_fill().gap(layout.medium).children(|ui| {
                        ui.text("已配置")
                            .text_size(px("fs-settings-section"))
                            .font_medium();
                        for (key, cfg) in custom {
                            let missing_auth = !self.accounts.rpc.refreshing
                                && self
                                    .accounts
                                    .rpc
                                    .providers
                                    .iter()
                                    .any(|p| p.id == *key && !p.saved());
                            if let Some(a) = models_providers::card(
                                ui,
                                key,
                                cfg,
                                &q,
                                &mut self.collapsed,
                                missing_auth,
                            ) {
                                action = Some(a);
                            }
                        }
                        if stored {
                            self.accounts.stored(ui, &q, providers);
                        }
                    });
                });
            }
            ui.column()
                .w_fill()
                .gap(layout.medium)
                .children(|ui| self.accounts.directory(ui, &q, providers));
            ui.row()
                .w_fill()
                .gap(layout.small)
                .items_center()
                .children(|ui| {
                    if let Ok(path) = config::models_path() {
                        ui.text(path.display())
                            .mono()
                            .text_size(px("fs-code"))
                            .text_color(colors.secondary)
                            .selectable()
                            .truncate()
                            .w_fill();
                    }
                    if ui
                        .button("重新加载配置")
                        .small()
                        .ghost()
                        .icon(IconName::Refresh)
                        .disabled(self.accounts.rpc.busy)
                        .clicked()
                    {
                        reload = true;
                    }
                });
            if let Ok(doc) = loaded {
                if let Some(a) = action {
                    match a {
                        ProviderAction::EditProvider(k) => {
                            self.accounts.rpc.clear_discovery();
                            self.provider_dialog
                                .open_edit(ui, &k, &doc["providers"][&k])
                        }
                        ProviderAction::AddModel(k) => {
                            self.collapsed.remove(&k);
                            self.accounts.rpc.clear_discovery();
                            let cfg = &doc["providers"][&k];
                            self.accounts.rpc.discover(
                                cfg["api"].as_str().unwrap_or_default(),
                                cfg["baseUrl"].as_str().unwrap_or_default(),
                                cfg["apiKey"].as_str().unwrap_or_default(),
                            );
                            self.model_dialog.open_new(ui, &k);
                        }
                        ProviderAction::EditModel(k, idx) => {
                            self.accounts.rpc.clear_discovery();
                            self.model_dialog.open_edit(
                                ui,
                                &k,
                                idx,
                                &doc["providers"][&k]["models"][idx],
                            );
                        }
                        ProviderAction::Delete(k, idx) => {
                            let cfg = &doc["providers"][&k];
                            let name = cfg["name"].as_str().unwrap_or(&k);
                            let detail = if let Some(i) = idx {
                                let id = cfg["models"][i]["id"].as_str().unwrap_or_default();
                                format!("将从「{name}」中删除模型「{id}」，其他模型会保留。")
                            } else {
                                let n = cfg["models"].as_array().map_or(0, Vec::len);
                                format!("将删除「{name}」的接口配置及其下的 {n} 个模型。")
                            };
                            self.removal = Some((k, idx, detail));
                            ui.open_dialog(REMOVE);
                        }
                    }
                }
                if let Some(key) = self.provider_dialog.ui(ui, doc, &mut self.accounts.rpc) {
                    self.collapsed.remove(&key);
                    self.query.clear();
                    changed = true;
                }
                if self.model_dialog.ui(ui, doc, &mut self.accounts.rpc) {
                    self.query.clear();
                    changed = true;
                }
                if !ui.is_dialog_open(provider_dialog::DIALOG_ID)
                    && !ui.is_dialog_open(model_dialog::DIALOG_ID)
                {
                    self.accounts.rpc.cancel_discovery();
                }
                if let Some((key, index, detail)) = &self.removal {
                    let title = if index.is_some() {
                        "删除模型？"
                    } else {
                        "删除服务商？"
                    };
                    if ui
                        .alert_dialog(REMOVE, title)
                        .description(detail)
                        .confirm("确认删除")
                        .cancel("取消")
                        .danger()
                        .confirmed()
                    {
                        match model_store::commit(doc, |next| {
                            model_store::remove(next, key, *index)
                        }) {
                            Ok(()) => {
                                changed = true;
                            }
                            Err(e) => {
                                ui.toast(e).danger();
                            }
                        }
                    }
                }
            }
            self.accounts.dialogs(ui);
        });
        if reload {
            self.reload();
            self.accounts = Accounts::default();
        }
        if changed {
            self.accounts.refresh();
        }
        changed || account_changed
    }

    pub(super) fn reload(&mut self) {
        self.doc = None;
    }
}
