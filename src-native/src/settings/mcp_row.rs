use crate::sidebar_icons::actions as icons;
use cpui::Ui;
use serde_json::Value;

use super::list_primitives;
use crate::{skin, skin_tokens::px};

pub(super) enum McpRowAction {
    Toggle(bool),
    Edit,
    Delete,
}

pub(super) fn render(ui: &mut Ui<'_>, name: &str, cfg: &Value) -> Option<McpRowAction> {
    let colors = skin::palette(ui.theme().is_dark());
    let is_http = cfg["url"].as_str().is_some_and(|s| !s.is_empty())
        && cfg["command"].as_str().is_none_or(str::is_empty);
    let detail = server_detail(cfg);
    let desc = cfg["description"].as_str().unwrap_or("");
    let mut enabled =
        cfg["enabled"].as_bool().unwrap_or(true) && !cfg["disabled"].as_bool().unwrap_or(false);
    let mut act = None;
    list_primitives::list_row(
        ui,
        |ui| {
            ui.row()
                .gap(skin::layout().small)
                .items_center()
                .children(|ui| {
                    ui.text(name)
                        .text_size(px("fs-body"))
                        .text_color(colors.primary);
                    list_primitives::badge(ui, if is_http { "HTTP" } else { "stdio" }, is_http);
                });
            if !desc.is_empty() {
                ui.text(desc)
                    .text_size(px("fs-desc"))
                    .text_color(colors.secondary)
                    .w_fill();
            }
            ui.text(&detail)
                .mono()
                .text_size(px("fs-code"))
                .text_color(colors.secondary)
                .truncate()
                .w_fill();
        },
        |ui| {
            if ui.switch(&mut enabled, "").aria_label(name).changed() {
                act = Some(McpRowAction::Toggle(enabled));
            }
            if list_primitives::icon_action(ui, icons::EDIT, "编辑", false) {
                act = Some(McpRowAction::Edit);
            }
            if list_primitives::icon_action(ui, icons::TRASH, "删除服务器", true) {
                act = Some(McpRowAction::Delete);
            }
        },
    );
    act
}

fn server_detail(cfg: &Value) -> String {
    if let Some(url) = cfg["url"].as_str()
        && !url.is_empty()
    {
        return url.to_owned();
    }
    let cmd = cfg["command"].as_str().unwrap_or("");
    let args = cfg["args"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    format!("{cmd} {args}").trim().to_owned()
}
