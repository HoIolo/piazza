use cpui::{IconName, Ui};
use serde_json::{Value, json};

use super::{
    list_primitives,
    mcp_add::McpDialog,
    mcp_row::{self, McpRowAction},
    primitives,
};
use crate::{agent_resources, config, data_dir, external, skin, skin_tokens::px};

#[derive(Default)]
pub(super) struct McpPane {
    mcp_doc: Option<Value>,
    dialog: McpDialog,
    status: Option<String>,
}

impl McpPane {
    pub(super) fn servers_ui(&mut self, ui: &mut Ui<'_>) -> bool {
        if self.mcp_doc.is_none() {
            match agent_resources::mcp_path().and_then(|p| config::read_json(&p)) {
                Ok(v) => self.mcp_doc = Some(v),
                Err(e) => self.status = Some(e),
            }
        }
        let colors = skin::palette(ui.theme().is_dark());
        let path_label = agent_resources::mcp_path()
            .ok()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "mcp.json".into());
        ui.row()
            .w_fill()
            .pb(px("sp-4"))
            .gap(skin::layout().medium)
            .items_center()
            .children(|ui| {
                ui.text(&path_label)
                    .mono()
                    .text_size(px("fs-code"))
                    .text_color(colors.tertiary)
                    .truncate()
                    .w_fill();
                ui.row()
                    .gap(skin::layout().small)
                    .items_center()
                    .children(|ui| {
                        if let Ok(dir) = data_dir::agent_dir()
                            && list_primitives::pill_button(
                                ui,
                                Some(IconName::FolderOpen),
                                "打开配置目录",
                                false,
                            )
                        {
                            let _ = external::open_with("", &dir.to_string_lossy());
                        }
                        if list_primitives::pill_button(
                            ui,
                            Some(IconName::Plus),
                            "添加服务器",
                            false,
                        ) {
                            self.dialog.open_new(ui);
                        }
                    });
            });
        let mut changed = self.mcp_list_card(ui);
        if let Some(doc) = self.mcp_doc.clone()
            && let Some(save) = self.dialog.ui(ui, &doc)
        {
            changed |= self.mutate_mcp(|v| super::mcp_form::apply_save(v, save));
        }
        if let Some(status) = &self.status {
            ui.text(status).text_sm().muted().w_fill();
        }
        changed
    }

    fn mcp_list_card(&mut self, ui: &mut Ui<'_>) -> bool {
        let Some(doc) = self.mcp_doc.clone() else {
            return false;
        };
        let servers = doc.get("mcpServers").and_then(Value::as_object);
        let (mut toggle, mut edit, mut remove) = (None, None, None);
        primitives::card(ui, None, |ui| {
            let Some(map) = servers.filter(|m| !m.is_empty()) else {
                list_primitives::empty_state(
                    ui,
                    "还没有配置 MCP 服务器，点击右上角「添加服务器」添加",
                );
                return;
            };
            for (idx, (name, cfg)) in map.iter().enumerate() {
                if idx > 0 {
                    primitives::divider(ui);
                }
                match mcp_row::render(ui, name, cfg) {
                    Some(McpRowAction::Toggle(on)) => toggle = Some((name.clone(), on)),
                    Some(McpRowAction::Edit) => edit = Some((name.clone(), cfg.clone())),
                    Some(McpRowAction::Delete) => remove = Some(name.clone()),
                    None => {}
                }
            }
        });
        if let Some((name, cfg)) = edit {
            self.dialog.open_edit(ui, &name, &cfg);
        }
        let mut changed = false;
        if let Some((name, enabled)) = toggle {
            changed |= self.mutate_mcp(|v| {
                v["mcpServers"][&name]["enabled"] = json!(enabled);
                if let Some(obj) = v["mcpServers"][&name].as_object_mut() {
                    obj.remove("disabled");
                }
            });
        }
        if let Some(name) = remove {
            changed |= self.mutate_mcp(|v| {
                if let Some(map) = v["mcpServers"].as_object_mut() {
                    map.remove(&name);
                }
            });
        }
        changed
    }

    fn mutate_mcp(&mut self, edit: impl FnOnce(&mut Value)) -> bool {
        let Some(mut doc) = self.mcp_doc.clone() else {
            return false;
        };
        edit(&mut doc);
        match agent_resources::mcp_path().and_then(|p| config::write_json(&p, &doc)) {
            Ok(()) => {
                (self.mcp_doc, self.status) = (Some(doc), Some("已保存 mcp.json".into()));
                true
            }
            Err(e) => {
                self.status = Some(e);
                false
            }
        }
    }
}
