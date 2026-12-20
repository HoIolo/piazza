use crate::sidebar_icons::actions as icons;
use cpui::Ui;
use serde_json::Value;

use super::{
    accounts::Accounts,
    list_primitives,
    model_dialog::ModelDialog,
    model_draft::apply_provider_save,
    models_providers::{self, ProviderAction},
    primitives,
    provider_dialog::ProviderDialog,
};
use crate::{config, skin, skin_tokens::px};

#[derive(Default)]
pub(super) struct ModelsPane {
    tab: usize,
    accounts: Accounts,
    doc: Option<Value>,
    provider_dialog: ProviderDialog,
    model_dialog: ModelDialog,
    status: Option<String>,
}

impl ModelsPane {
    #[cfg(test)]
    pub(super) fn preview_providers(&mut self) {
        self.tab = 2;
    }

    pub(super) fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        let cur = ["oauth", "api_key", "custom"][self.tab.min(2)];
        ui.column().w_fill().gap(px("sp-4")).children(|ui| {
            ui.row().w_fill().children(|ui| {
                let opts = [
                    ("oauth", "账号与订阅"),
                    ("api_key", "厂商 API Key"),
                    ("custom", "自定义服务商"),
                ];
                if let Some(pick) = primitives::segmented(ui, &opts, cur) {
                    self.tab = match pick {
                        "api_key" => 1,
                        "custom" => 2,
                        _ => 0,
                    };
                }
            });
            let changed = match self.tab {
                1 => self.accounts.ui(ui, "api_key"),
                2 => self.providers_ui(ui),
                _ => self.accounts.ui(ui, "oauth"),
            };
            if let Some(status) = &self.status {
                ui.text(status).text_sm().muted().w_fill();
            }
            changed
        })
    }

    pub(super) fn reload(&mut self) {
        self.doc = None;
    }

    fn providers_ui(&mut self, ui: &mut Ui<'_>) -> bool {
        let colors = skin::palette(ui.theme().is_dark());
        ui.row()
            .w_fill()
            .gap(skin::layout().gutter)
            .items_center()
            .children(|ui| {
                let path = config::models_path()
                    .ok()
                    .map_or_else(|| "models.json".into(), |p| p.display().to_string());
                ui.text(format!("配置文件：{path}"))
                    .mono()
                    .text_size(px("fs-code"))
                    .text_color(colors.secondary)
                    .truncate()
                    .w_fill();
                if list_primitives::pill_button(ui, Some(icons::PLUS), "添加自定义服务商", false)
                {
                    self.provider_dialog.open_new(ui);
                }
            });
        if self.doc.is_none() {
            match config::models_path().and_then(|p| config::read_json(&p)) {
                Ok(v) => self.doc = Some(v),
                Err(e) => self.status = Some(e),
            }
        }
        let Some(doc) = self.doc.clone() else {
            return false;
        };
        let mut changed = false;
        match models_providers::render(ui, &doc) {
            Some(ProviderAction::EditProvider(k)) => {
                self.provider_dialog
                    .open_edit(ui, &k, &doc["providers"][&k]);
            }
            Some(ProviderAction::DeleteProvider(k)) => {
                changed |= self.mutate_doc(|v| {
                    if let Some(m) = v.get_mut("providers").and_then(Value::as_object_mut) {
                        m.remove(&k);
                    }
                });
            }
            Some(ProviderAction::AddModel(k)) => self.model_dialog.open_new(ui, &k),
            Some(ProviderAction::EditModel(k, idx)) => {
                self.model_dialog
                    .open_edit(ui, &k, idx, &doc["providers"][&k]["models"][idx]);
            }
            Some(ProviderAction::DeleteModel(k, idx)) => {
                changed |= self.mutate_doc(|v| {
                    if let Some(arr) = v["providers"][&k]["models"].as_array_mut()
                        && idx < arr.len()
                    {
                        arr.remove(idx);
                    }
                });
            }
            None => {}
        }
        if let Some(save) = self.provider_dialog.ui(ui, &doc) {
            changed |= self.mutate_doc(|v| apply_provider_save(v, save));
        }
        if let Some(save) = self.model_dialog.ui(ui, &doc) {
            changed |= self.mutate_doc(|v| {
                if let Some(arr) = v["providers"][&save.provider_key]["models"].as_array_mut() {
                    if let Some(i) = save.index.filter(|&i| i < arr.len()) {
                        arr[i] = save.model;
                    } else {
                        arr.push(save.model);
                    }
                }
            });
        }
        changed
    }

    fn mutate_doc(&mut self, edit: impl FnOnce(&mut Value)) -> bool {
        let Some(mut doc) = self.doc.clone() else {
            return false;
        };
        edit(&mut doc);
        match config::models_path().and_then(|p| config::write_json(&p, &doc)) {
            Ok(()) => {
                (self.doc, self.status) = (Some(doc), Some("已保存，原文件备份为 .bak".into()));
                true
            }
            Err(e) => {
                self.status = Some(e);
                false
            }
        }
    }
}
