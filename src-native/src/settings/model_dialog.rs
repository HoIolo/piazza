use cpui::Ui;
use serde_json::Value;

use super::{
    accounts_rpc::AccountsRpc,
    form_fields, model_controls, model_discovery,
    model_draft::{ModelDraft, from_value},
    model_store,
};
use crate::{chat_ui::motion::ease, form_controls, skin};

pub const DIALOG_ID: &str = "settings-model";

#[derive(Default)]
pub(super) struct ModelDialog {
    draft: ModelDraft,
    error: Option<String>,
}

impl ModelDialog {
    pub(super) fn open_new(&mut self, ui: &mut Ui<'_>, provider_key: &str) {
        self.draft = ModelDraft::new(provider_key);
        self.error = None;
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn open_edit(&mut self, ui: &mut Ui<'_>, provider_key: &str, idx: usize, m: &Value) {
        self.draft = from_value(provider_key, idx, m);
        self.error = None;
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn ui(&mut self, ui: &mut Ui<'_>, doc: &mut Value, rpc: &mut AccountsRpc) -> bool {
        let d = &mut self.draft;
        let title = if d.index.is_some() {
            "编辑模型"
        } else {
            "添加模型"
        };
        let provider = doc["providers"][&d.provider_key]["name"]
            .as_str()
            .unwrap_or(&d.provider_key);
        let subtitle = format!("服务商 · {provider}");
        let cfg = &doc["providers"][&d.provider_key];
        let api = cfg["api"].as_str().unwrap_or_default();
        let address = cfg["baseUrl"].as_str().unwrap_or_default();
        let can_discover =
            d.index.is_none() && model_discovery::supported(api) && !address.is_empty();
        let manual =
            !can_discover || rpc.discovery.count() == 0 || *d != ModelDraft::new(&d.provider_key);
        let save = model_controls::editor(
            ui,
            DIALOG_ID,
            title,
            &subtitle,
            self.error.as_deref(),
            "保存",
            |ui| {
                if can_discover && rpc.discovery.panel(ui, cfg, true) {
                    rpc.discover(api, address, cfg["apiKey"].as_str().unwrap_or_default());
                }
                ui.reveal_height("manual-model", manual, ease, |ui| {
                    ui.column()
                        .w_fill()
                        .gap(skin::layout().gutter)
                        .children(|ui| {
                            form_fields::field(
                                ui,
                                "模型 ID",
                                Some("请填写服务商 API 使用的完整模型 ID。"),
                                |ui| {
                                    form_controls::text_input(ui, &mut d.id)
                                        .placeholder("例如 deepseek-chat")
                                        .autofocus()
                                        .show();
                                },
                            );
                            model_controls::details(ui, d);
                        });
                });
            },
        );
        if !save {
            return false;
        }
        match model_store::commit(doc, |next| {
            if manual {
                model_store::save_model(next, d)?;
            }
            if can_discover {
                rpc.discovery.append(next, &d.provider_key)?;
            }
            Ok(())
        }) {
            Ok(()) => {
                ui.close_dialog(DIALOG_ID);
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }
}
