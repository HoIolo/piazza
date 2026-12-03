use cpui::Ui;
use serde_json::{Map, Value, json};

use super::form_fields::{self, API_OPTIONS};
use crate::form_controls;

pub const DIALOG_ID: &str = "settings-provider";

#[derive(Default)]
pub(super) struct ProviderDialog {
    original_key: Option<String>,
    key: String,
    name: String,
    api: String,
    base_url: String,
    api_key: String,
    error: Option<String>,
}

pub(super) struct ProviderSave {
    pub original_key: Option<String>,
    pub key: String,
    pub patch: Map<String, Value>,
}

impl ProviderDialog {
    pub(super) fn open_new(&mut self, ui: &mut Ui<'_>) {
        *self = Self {
            api: "openai-completions".into(),
            ..Self::default()
        };
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn open_edit(&mut self, ui: &mut Ui<'_>, key: &str, cfg: &Value) {
        *self = Self {
            original_key: Some(key.to_owned()),
            key: key.to_owned(),
            name: cfg["name"].as_str().unwrap_or("").to_owned(),
            api: cfg["api"]
                .as_str()
                .unwrap_or("openai-completions")
                .to_owned(),
            base_url: cfg["baseUrl"].as_str().unwrap_or("").to_owned(),
            api_key: cfg["apiKey"].as_str().unwrap_or("").to_owned(),
            error: None,
        };
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn ui(&mut self, ui: &mut Ui<'_>, doc: &Value) -> Option<ProviderSave> {
        let title = if self.original_key.is_some() {
            "编辑 Provider"
        } else {
            "添加 Provider"
        };
        let mut outcome = None;
        ui.dialog(DIALOG_ID).title(title).children(|ui| {
            ui.column().w_fill().gap(14.0).children(|ui| {
                form_fields::field(ui, "显示名称", None, |ui| {
                    form_controls::text_input(ui, &mut self.name)
                        .placeholder("如 我的中转站")
                        .autofocus()
                        .show();
                });
                form_fields::field(
                    ui,
                    "标识",
                    Some("写进 models.json 的键名，也是设置里「默认 Provider」要填的值"),
                    |ui| {
                        form_controls::text_input(ui, &mut self.key)
                            .placeholder("如 my-proxy")
                            .show();
                    },
                );
                form_fields::field(ui, "API 类型", None, |ui| {
                    let mut cur = self.api.as_str();
                    if form_controls::select(ui, &mut cur, &API_OPTIONS)
                        .full_width()
                        .show()
                    {
                        self.api = cur.to_owned();
                    }
                });
                form_fields::field(ui, "Base URL", None, |ui| {
                    form_controls::text_input(ui, &mut self.base_url)
                        .placeholder("https://api.example.com/v1")
                        .show();
                });
                form_fields::field(
                    ui,
                    "API Key",
                    Some("留空则用 /login 存下的凭据；支持 $环境变量 与 !命令 取值"),
                    |ui| {
                        form_controls::text_input(ui, &mut self.api_key)
                            .password()
                            .revealable()
                            .placeholder("sk-…")
                            .show();
                    },
                );
                outcome = form_fields::footer(ui, self.error.as_deref(), "保存");
            });
        });
        match outcome {
            Some(false) => {
                ui.close_dialog(DIALOG_ID);
                None
            }
            Some(true) => self.validate_and_build(ui, doc),
            None => None,
        }
    }

    fn validate_and_build(&mut self, ui: &mut Ui<'_>, doc: &Value) -> Option<ProviderSave> {
        let key = self.key.trim().to_owned();
        if key.is_empty() {
            self.error = Some("标识不能为空".into());
            return None;
        }
        let exists = doc
            .get("providers")
            .and_then(Value::as_object)
            .is_some_and(|m| m.contains_key(&key));
        if self.original_key.as_deref() != Some(key.as_str()) && exists {
            self.error = Some(format!("标识「{key}」已被占用"));
            return None;
        }
        let base_url = self.base_url.trim().to_owned();
        if base_url.is_empty() {
            self.error = Some("Base URL 不能为空".into());
            return None;
        }
        let mut patch = Map::new();
        patch.insert("api".into(), json!(self.api));
        patch.insert("baseUrl".into(), json!(base_url));
        if !self.name.trim().is_empty() {
            patch.insert("name".into(), json!(self.name.trim()));
        }
        if !self.api_key.trim().is_empty() {
            patch.insert("apiKey".into(), json!(self.api_key.trim()));
        }
        self.error = None;
        ui.close_dialog(DIALOG_ID);
        Some(ProviderSave {
            original_key: self.original_key.clone(),
            key,
            patch,
        })
    }
}
