use cpui::Ui;
use serde_json::{Value, json};

use super::primitives;
use crate::{data_dir, external, form_controls};

pub(super) fn execution_and_data_cards(ui: &mut Ui<'_>, settings: &mut Value) -> bool {
    let mut dirty = false;
    let mut compact = settings["compaction"]["enabled"].as_bool().unwrap_or(true);
    let mut retry = settings["retry"]["enabled"].as_bool().unwrap_or(true);
    let mut auto_img = settings["images"]["autoResize"].as_bool().unwrap_or(true);
    primitives::card(ui, Some("执行与容错"), |ui| {
        if primitives::toggle_row(
            ui,
            "自动压缩上下文",
            "超过当前模型的压缩阈值时，自动总结早期对话。可在输入框的模型菜单查看阈值。",
            &mut compact,
        ) {
            ensure_obj(settings, "compaction")["enabled"] = json!(compact);
            dirty = true;
        }
        primitives::divider(ui);
        if primitives::toggle_row(
            ui,
            "遇错自动重试",
            "遭遇网络抖动或服务端限流等临时性错误时自动指数退避重试",
            &mut retry,
        ) {
            ensure_obj(settings, "retry")["enabled"] = json!(retry);
            dirty = true;
        }
        ui.reveal_height(
            "settings-retry-count",
            retry,
            crate::chat_ui::motion::ease,
            |ui| {
                primitives::divider(ui);
                let mut count = settings["retry"]["maxRetries"].as_u64().unwrap_or(3);
                let options = [(1, "1 次"), (2, "2 次"), (3, "3 次"), (5, "5 次")];
                primitives::row(ui, "最大重试次数", None, |ui| {
                    if form_controls::select(ui, &mut count, &options)
                        .compact()
                        .show()
                    {
                        ensure_obj(settings, "retry")["maxRetries"] = json!(count);
                        dirty = true;
                    }
                });
            },
        );
        primitives::divider(ui);
        if primitives::toggle_row(
            ui,
            "图片发送前自动缩放",
            "将超大图片缩放至 2000×2000 以内再提交给模型，兼顾清晰度与 token 占用",
            &mut auto_img,
        ) {
            ensure_obj(settings, "images")["autoResize"] = json!(auto_img);
            dirty = true;
        }
    });
    if let Ok(dir) = data_dir::agent_dir() {
        let path = dir.to_string_lossy().into_owned();
        primitives::card(ui, Some("数据与配置"), |ui| {
            primitives::row(ui, "配置目录", Some(&path), |ui| {
                if ui.button("打开目录").outline().small().clicked() {
                    let _ = external::open_with("", &path);
                }
            });
        });
    }
    dirty
}

pub(super) fn ensure_obj<'a>(root: &'a mut Value, key: &str) -> &'a mut Value {
    if !root.get(key).is_some_and(Value::is_object) {
        root[key] = json!({});
    }
    &mut root[key]
}
