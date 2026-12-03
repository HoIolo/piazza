use cpui::Ui;
use serde_json::{Value, json};

use crate::form_controls;

pub(super) fn prompt_ui(ui: &mut Ui<'_>, prompt: &Value, answer: &mut String) -> Option<Value> {
    let id = prompt["id"].as_str()?;
    let body = &prompt["prompt"];
    ui.text(body["message"].as_str().unwrap_or("请完成账号授权"))
        .w_fill();
    let submitted = if let Some(options) = body["options"].as_array() {
        options
            .iter()
            .find_map(|option| {
                ui.button(option["label"].as_str().unwrap_or_default())
                    .clicked()
                    .then(|| option["id"].as_str())
                    .flatten()
            })
            .map(str::to_owned)
    } else {
        let placeholder = body["placeholder"].as_str().unwrap_or_default();
        let input = form_controls::text_input(ui, answer).placeholder(placeholder);
        let enter = if body["type"] == "secret" {
            input.password().revealable().show().submitted()
        } else {
            input.show().submitted()
        };
        (ui.button("提交").primary().clicked() || enter).then(|| std::mem::take(answer))
    };
    submitted.map(|value| json!({ "type": "account_answer", "id": id, "value": value }))
}

pub(super) fn notices(ui: &mut Ui<'_>, notice: &Value) {
    for name in ["message", "instructions", "userCode"] {
        if let Some(text) = notice[name].as_str() {
            ui.text(text).w_fill().selectable();
        }
    }
    for name in ["url", "verificationUri"] {
        if let Some(url) = notice[name].as_str().filter(|url| {
            url::Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "https" | "http"))
        }) {
            if ui.button("打开授权页面").link().clicked() {
                let _ = open::that_detached(url);
            }
        }
    }
}
