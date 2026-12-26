use cpui::Ui;
use serde_json::{Value, json};

use super::accounts_rpc::AccountsRpc;
use crate::{chat_ui::motion, form_controls, protocol, skin};

pub(super) const LOGIN: &str = "settings-account";
pub(super) const LOGOUT: &str = "settings-logout";

pub(super) fn dialogs(
    ui: &mut Ui<'_>,
    rpc: &mut AccountsRpc,
    title: &str,
    logout: Option<&(String, String)>,
) {
    if let Some((id, name)) = logout
        && ui
            .alert_dialog(LOGOUT, "移除授权？")
            .description(format!(
                "将移除本机保存的 {name} 凭据。再次使用时需要重新授权。"
            ))
            .cancel("取消")
            .confirm("确认移除")
            .danger()
            .confirmed()
    {
        rpc.send(json!({"type":"account_logout","provider":id}));
    }
    let was_open = ui.is_dialog_open(LOGIN);
    let reply = ui
        .dialog(LOGIN)
        .title(title)
        .children(|ui| {
            let key = rpc.prompt["id"].as_str().unwrap_or("waiting");
            motion::rise_in(ui, (key, rpc.error.is_some()), |ui| {
                ui.column()
                    .w_fill()
                    .gap(skin::layout().medium)
                    .children(|ui| {
                        if let Some(error) = &rpc.error {
                            let colors = skin::palette(ui.theme().is_dark());
                            ui.text(error).w_fill().text_color(colors.error);
                            if ui.button("关闭").outline().clicked() {
                                ui.close_dialog(LOGIN);
                            }
                            return None;
                        }
                        notices(ui, &rpc.notice);
                        if rpc.prompt.is_null() && rpc.notice.is_null() {
                            ui.row()
                                .gap(skin::layout().small)
                                .items_center()
                                .children(|ui| {
                                    ui.spinner().size(skin::layout().gutter);
                                    ui.text("正在等待服务商响应…").muted();
                                });
                        }
                        prompt_ui(ui, &rpc.prompt, &mut rpc.answer)
                    })
            })
        })
        .flatten();
    if let Some(reply) = reply {
        rpc.send(reply);
        rpc.prompt = Value::Null;
        rpc.answer.clear();
    }
    if was_open && !ui.is_dialog_open(LOGIN) {
        if rpc.busy && !rpc.cancelling {
            rpc.send(protocol::command("account_cancel"));
            rpc.answer.clear();
        } else if rpc.worker.is_some() {
            rpc.error = None;
        }
    }
}

fn prompt_ui(ui: &mut Ui<'_>, prompt: &Value, answer: &mut String) -> Option<Value> {
    let mut submitted = None;
    let mut input = false;
    let mut enter = false;
    let id = prompt["id"].as_str();
    let body = &prompt["prompt"];
    let secret = body["type"] == "secret";
    if let Some(key) = id {
        ui.key(key, |ui| {
            let message = body["message"].as_str().unwrap_or("请完成账号授权");
            let label = if secret && message.ends_with("API key") {
                "API Key"
            } else {
                message
            };
            ui.text(label).w_fill();
            if let Some(options) = body["options"].as_array() {
                for option in options {
                    if ui
                        .button(option["label"].as_str().unwrap_or_default())
                        .w_fill()
                        .clicked()
                    {
                        submitted = option["id"].as_str().map(str::to_owned);
                    }
                }
            } else {
                input = true;
                let placeholder = body["placeholder"].as_str().unwrap_or(if secret {
                    "粘贴密钥"
                } else {
                    ""
                });
                let field = form_controls::text_input(ui, answer)
                    .placeholder(placeholder)
                    .autofocus();
                enter = if secret {
                    field.password().revealable().show().submitted()
                } else {
                    field.show().submitted()
                };
            }
        });
    }
    ui.row()
        .w_fill()
        .justify_end()
        .gap(skin::layout().small)
        .children(|ui| {
            if ui.button("取消授权").outline().clicked() {
                ui.close_dialog(LOGIN);
            }
            if input {
                let empty = secret && answer.trim().is_empty();
                let submit = ui.button("提交").primary().disabled(empty).clicked();
                if !empty && (submit || enter) {
                    submitted = Some(std::mem::take(answer));
                }
            }
        });
    submitted.map(|value| json!({ "type": "account_answer", "id": id, "value": value }))
}

fn notices(ui: &mut Ui<'_>, notice: &Value) {
    for name in ["message", "instructions", "userCode"] {
        if let Some(text) = notice[name].as_str() {
            ui.text(text).w_fill().selectable();
        }
    }
    for name in ["url", "verificationUri"] {
        if let Some(url) = notice[name].as_str().filter(|url| {
            url::Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "https" | "http"))
        }) && ui.button("打开授权页面").link().clicked()
        {
            let _ = open::that_detached(url);
        }
    }
}
