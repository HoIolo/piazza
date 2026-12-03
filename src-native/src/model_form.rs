use cpui::Ui;
use serde_json::{Value, json};

use crate::{config, form_controls};

#[derive(Default)]
pub struct ModelForm {
    provider: String,
    base_url: String,
    api_key: String,
    model_id: String,
    error: Option<String>,
}

impl ModelForm {
    pub fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        form_controls::text_input(ui, &mut self.provider)
            .placeholder("服务商标识")
            .autofocus()
            .show();
        form_controls::text_input(ui, &mut self.base_url)
            .placeholder("接口地址，例如 https://api.example.com/v1")
            .show();
        form_controls::text_input(ui, &mut self.model_id)
            .placeholder("模型 ID")
            .show();
        form_controls::text_input(ui, &mut self.api_key)
            .password()
            .revealable()
            .placeholder("API Key 或环境变量名")
            .show();
        if let Some(error) = &self.error {
            ui.text(error).w_fill();
        }
        if ui.button("保存模型").primary().clicked() {
            match self.save() {
                Ok(()) => {
                    *self = Self::default();
                    return true;
                }
                Err(error) => self.error = Some(error),
            }
        }
        false
    }

    fn save(&self) -> Result<(), String> {
        let name = self.provider.trim();
        let model = self.model_id.trim();
        if name.is_empty() || model.is_empty() {
            return Err("请填写服务商标识和模型 ID。".into());
        }
        let endpoint = self.base_url.trim();
        if !(endpoint.starts_with("https://") || endpoint.starts_with("http://")) {
            return Err("接口地址须以 https:// 或 http:// 开头。".into());
        }

        let path = config::models_path()?;
        let mut document = config::read_json(&path)?;
        let root = document
            .as_object_mut()
            .ok_or("models.json 须为 JSON 对象。")?;
        let providers = root
            .entry("providers")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or("models.json 的 providers 须为 JSON 对象。")?;
        let provider = providers.entry(name).or_insert_with(
            || json!({ "baseUrl": endpoint, "api": "openai-completions", "models": [] }),
        );
        extend_provider(provider, model, endpoint, self.api_key.trim())?;
        config::write_json(&path, &document)
    }
}

fn extend_provider(
    provider: &mut Value,
    model: &str,
    endpoint: &str,
    key: &str,
) -> Result<(), String> {
    let fields = provider
        .as_object_mut()
        .ok_or("服务商配置须为 JSON 对象。")?;
    if let Some(existing) = fields.get("baseUrl").and_then(Value::as_str) {
        if existing.trim_end_matches('/') != endpoint.trim_end_matches('/') {
            return Err("同名服务商已使用其他接口地址。请使用新的服务商标识。".into());
        }
    }
    if let Some(existing) = fields.get("api").and_then(Value::as_str) {
        if existing != "openai-completions" {
            return Err("请为 OpenAI 兼容接口使用新的服务商标识。".into());
        }
    }
    let models = fields
        .entry("models")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or("服务商的 models 须为 JSON 数组。")?;
    if !models.iter().any(|item| item["id"].as_str() == Some(model)) {
        models.push(json!({ "id": model, "name": model }));
    }
    if !key.is_empty() {
        fields.insert("apiKey".into(), json!(key));
    }
    Ok(())
}
