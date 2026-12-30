mod headers;

use cpui::Ui;
use serde_json::{Value, json};
use url::Url;

use super::{
    accounts_rpc::AccountsRpc,
    form_fields, model_controls, model_discovery,
    model_draft::{self, ModelDraft},
    model_store, primitives,
};
use crate::{chat_ui::motion::ease, form_controls, skin, skin_tokens::px};

pub const DIALOG_ID: &str = "settings-provider";

#[derive(Default)]
pub(super) struct ProviderDialog {
    original_key: Option<String>,
    key: String,
    name: String,
    api: String,
    base_url: String,
    api_key: String,
    headers: headers::HeaderDraft,
    first: ModelDraft,
    advanced: bool,
    auto_fetch: bool,
    key_edited: bool,
    error: Option<String>,
}

impl ProviderDialog {
    pub(super) fn open_new(&mut self, ui: &mut Ui<'_>) {
        *self = Self {
            api: "openai-completions".into(),
            first: ModelDraft::new(""),
            ..Self::default()
        };
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn open_edit(&mut self, ui: &mut Ui<'_>, key: &str, cfg: &Value) {
        let read = |field: &str| cfg[field].as_str().unwrap_or_default().to_owned();
        *self = Self {
            original_key: Some(key.to_owned()),
            key: key.to_owned(),
            name: read("name"),
            api: read("api"),
            base_url: read("baseUrl"),
            api_key: read("apiKey"),
            headers: headers::HeaderDraft::read(cfg),
            ..Self::default()
        };
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn ui(
        &mut self,
        ui: &mut Ui<'_>,
        doc: &mut Value,
        rpc: &mut AccountsRpc,
    ) -> Option<String> {
        let new = self.original_key.is_none();
        let (title, desc, confirm) = if new {
            (
                "添加自定义服务商",
                "填写地址和密钥后自动拉取，也可以手动添加模型。",
                "添加服务商",
            )
        } else {
            ("编辑服务商", "此处的更改将应用到使用该接口的模型。", "保存")
        };
        let cfg = self
            .original_key
            .as_ref()
            .map_or(&Value::Null, |k| &doc["providers"][k]);
        let save = model_controls::editor(
            ui,
            DIALOG_ID,
            title,
            desc,
            self.error.as_deref(),
            confirm,
            |ui| {
                let mut editing = false;
                let mut changed = false;
                form_fields::field(ui, "接口地址 · Base URL", None, |ui| {
                    let response = form_controls::text_input(ui, &mut self.base_url)
                        .placeholder("https://api.example.com/v1")
                        .autofocus()
                        .show();
                    changed |= response.changed();
                    editing |= response.focused();
                });
                let last_api = self.api.clone();
                model_controls::api_field(ui, &mut self.api, (!new).then_some("使用原有默认协议"));
                changed |= self.api != last_api;
                form_fields::field(
                    ui,
                    "API Key",
                    Some(if new {
                        "可填 $环境变量或 !命令。已有账号授权时可留空。"
                    } else {
                        "清空会移除此处保存的密钥。支持 $环境变量或 !命令。"
                    }),
                    |ui| {
                        let response = form_controls::text_input(ui, &mut self.api_key)
                            .password()
                            .revealable()
                            .placeholder("sk-…")
                            .show();
                        editing |= response.focused();
                        changed |= response.changed();
                        self.key_edited |= response.changed();
                    },
                );
                if changed {
                    rpc.clear_discovery();
                    self.auto_fetch = new && !self.api_key.trim().is_empty();
                }
                let suggestion = suggest_key(&self.base_url);
                ui.row().w_fill().gap(skin::layout().medium).children(|ui| {
                    ui.column().fill().children(|ui| {
                        form_fields::field(ui, "显示名称", None, |ui| {
                            form_controls::text_input(ui, &mut self.name)
                                .placeholder("默认使用标识")
                                .show();
                        });
                    });
                    ui.column().fill().children(|ui| {
                        let label = if new {
                            "服务商标识（自动生成）"
                        } else {
                            "服务商标识"
                        };
                        form_fields::field(ui, label, None, |ui| {
                            let hint = suggestion
                                .as_deref()
                                .filter(|_| new)
                                .unwrap_or("例如 my-proxy");
                            form_controls::text_input(ui, &mut self.key)
                                .placeholder(hint)
                                .show();
                        });
                    });
                });
                self.headers.ui(ui, &self.base_url, &self.api);
                let compatible = model_discovery::supported(&self.api);
                ui.reveal_height("provider-discovery", compatible, ease, |ui| {
                    let different_host = !new
                        && !self.api_key.is_empty()
                        && !self.key_edited
                        && Url::parse(cfg["baseUrl"].as_str().unwrap_or(""))
                            .ok()
                            .map(|v| v.origin())
                            != Url::parse(self.base_url.trim()).ok().map(|v| v.origin());
                    let enabled = suggestion.is_some() && compatible && !different_host;
                    let fetch = rpc.discovery.panel(ui, cfg, enabled);
                    if different_host {
                        ui.text("接口地址已更换，请重新填写密钥后拉取。")
                            .muted()
                            .text_size(px("fs-desc"));
                    }
                    if enabled
                        && (fetch || (self.auto_fetch && !editing))
                        && ui.is_dialog_open(DIALOG_ID)
                    {
                        self.auto_fetch = false;
                        rpc.discover(&self.api, &self.base_url, &self.api_key);
                    }
                });
                if new {
                    primitives::divider(ui);
                    let manual = rpc.discovery.count() == 0 || self.first != ModelDraft::new("");
                    ui.reveal_height("manual-first", manual, ease, |ui| {
                        ui.column()
                            .w_fill()
                            .gap(skin::layout().small)
                            .children(|ui| {
                                form_fields::field(
                                    ui,
                                    "首个模型 ID",
                                    Some("填写 API 使用的模型 ID，也可以稍后添加。"),
                                    |ui| {
                                        form_controls::text_input(ui, &mut self.first.id)
                                            .placeholder("例如 deepseek-chat")
                                            .show();
                                    },
                                );
                                ui.column().w_fill().gap(px("sp-2")).children(|ui| {
                                    model_controls::disclosure(
                                        ui,
                                        "模型参数与能力",
                                        &mut self.advanced,
                                    );
                                    ui.reveal_height("first-model", self.advanced, ease, |ui| {
                                        model_controls::details(ui, &mut self.first);
                                    });
                                });
                            });
                    });
                }
            },
        );
        if !save {
            return None;
        }
        let mut saved = None;
        match model_store::commit(doc, |next| {
            let key = self.apply(next)?;
            rpc.discovery.append(next, &key)?;
            saved = Some(key);
            Ok(())
        }) {
            Ok(()) => {
                ui.close_dialog(DIALOG_ID);
                saved
            }
            Err(e) => {
                self.error = Some(e);
                None
            }
        }
    }

    fn apply(&self, doc: &mut Value) -> Result<String, String> {
        let url = self.base_url.trim();
        let suggested = suggest_key(url);
        if suggested.is_none()
            && !(url.is_empty()
                && self
                    .original_key
                    .as_ref()
                    .is_some_and(|k| doc["providers"][k].get("baseUrl").is_none()))
        {
            return Err("请填写完整的 http:// 或 https:// 接口地址".into());
        }
        let key = match (self.key.trim(), self.original_key.is_none()) {
            ("", true) => suggested.as_deref().ok_or("请填写服务商标识")?,
            ("", false) => return Err("服务商标识不能为空".into()),
            (key, _) => key,
        };
        let providers = doc
            .as_object_mut()
            .ok_or("models.json 须为 JSON 对象")?
            .entry("providers")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or("providers 须为 JSON 对象")?;
        if self.original_key.as_deref() != Some(key) && providers.contains_key(key) {
            return Err(format!(
                "标识「{key}」已存在，请更换标识或在该服务商下添加模型"
            ));
        }
        let mut cfg = if let Some(old) = &self.original_key {
            providers.get(old).cloned().ok_or("找不到要编辑的服务商")?
        } else {
            let mut models = Vec::new();
            if !self.first.id.trim().is_empty() {
                models.push(model_draft::build_save(&self.first, &Value::Null)?);
            } else if self.first != ModelDraft::new("") {
                return Err("已填写模型参数，请补充首个模型 ID".into());
            }
            json!({ "models": models })
        };
        let fields = cfg.as_object_mut().ok_or("服务商配置须为 JSON 对象")?;
        self.headers.apply(fields)?;
        for (field, value) in [
            ("api", self.api.as_str()),
            ("baseUrl", url),
            ("name", self.name.trim()),
            ("apiKey", self.api_key.trim()),
        ] {
            if value.is_empty() {
                fields.remove(field);
            } else {
                fields.insert(field.to_owned(), json!(value));
            }
        }
        if let Some(old) = &self.original_key
            && old != key
        {
            providers.remove(old);
        }
        providers.insert(key.to_owned(), cfg);
        Ok(key.to_owned())
    }
}

fn suggest_key(url: &str) -> Option<String> {
    let url = Url::parse(url.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url
        .host_str()?
        .trim_matches(['[', ']'])
        .replace(['.', ':'], "-");
    Some(format!("custom-{host}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_setup_writes_first_model_and_never_overwrites_existing_provider() {
        let mut doc = json!({});
        let mut draft = ProviderDialog {
            api: "openai-completions".into(),
            first: ModelDraft::new(""),
            api_key: "$TEST_API_KEY".into(),
            ..Default::default()
        };
        draft.first.id = "example-v2".into();
        draft.first.has_image = true;
        for bad in ["", "not a URL", "file:///path"] {
            draft.base_url = bad.into();
            assert!(draft.apply(&mut doc).is_err());
        }
        draft.base_url = "https://proxy.example.com/v1".into();
        let key = draft.apply(&mut doc).unwrap();
        assert_eq!(key, "custom-proxy-example-com");
        let cfg = &doc["providers"][&key];
        assert_eq!(cfg["models"][0]["id"], "example-v2");
        assert_eq!(cfg["models"][0]["input"], json!(["text", "image"]));
        assert_eq!(cfg["apiKey"], "$TEST_API_KEY");
        let saved = doc.clone();
        assert!(draft.apply(&mut doc).is_err());
        assert_eq!(doc, saved);
        draft.original_key = Some(key.clone());
        draft.key = "renamed".into();
        draft.api_key.clear();
        draft.apply(&mut doc).unwrap();
        assert!(doc["providers"].get(&key).is_none());
        assert_eq!(
            doc["providers"]["renamed"]["models"],
            saved["providers"][&key]["models"]
        );
        assert!(doc["providers"]["renamed"].get("apiKey").is_none());
    }
}
