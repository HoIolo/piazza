use cpui::Ui;
use serde_json::Value;

use super::{
    form_fields,
    mcp_form::{McpDraft, McpSave, build_save},
    primitives,
};

pub const DIALOG_ID: &str = "settings-mcp";

#[derive(Default)]
pub(super) struct McpDialog {
    draft: McpDraft,
    error: Option<String>,
}

impl McpDialog {
    pub(super) fn open_new(&mut self, ui: &mut Ui<'_>) {
        (self.draft, self.error) = (McpDraft::fresh(), None);
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn open_edit(&mut self, ui: &mut Ui<'_>, name: &str, cfg: &Value) {
        (self.draft, self.error) = (McpDraft::from_entry(name, cfg), None);
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn ui(&mut self, ui: &mut Ui<'_>, doc: &Value) -> Option<McpSave> {
        let title = self
            .draft
            .previous_name
            .as_deref()
            .map_or_else(|| "添加 MCP 服务器".into(), |n| format!("编辑 MCP：{n}"));
        let mut outcome = None;
        ui.dialog(DIALOG_ID).title(&title).children(|ui| {
            ui.column().w_fill().gap(12.0).children(|ui| {
                form_fields::field(ui, "服务器名称", None, |ui| {
                    ui.text_input(&mut self.draft.name)
                        .placeholder("如 context7 或 github")
                        .autofocus()
                        .small()
                        .w_fill();
                });
                form_fields::field(ui, "传输方式", None, |ui| {
                    let opts = [("stdio", "本地命令 (stdio)"), ("http", "远程地址 (HTTP)")];
                    if let Some(pick) = primitives::segmented(ui, &opts, &self.draft.transport) {
                        self.draft.transport = pick.to_owned();
                    }
                });
                if self.draft.transport == "http" {
                    form_fields::field(ui, "服务 URL", None, |ui| {
                        ui.text_input(&mut self.draft.url)
                            .placeholder("https://example.com/mcp")
                            .small()
                            .w_fill();
                    });
                    form_fields::field(
                        ui,
                        "请求头 (Headers)",
                        Some("每行一个 Header=Value，可选"),
                        |ui| {
                            ui.textarea(&mut self.draft.headers)
                                .placeholder("Authorization=Bearer ...")
                                .multiline(3)
                                .w_fill();
                        },
                    );
                } else {
                    form_fields::field(ui, "启动命令", None, |ui| {
                        ui.text_input(&mut self.draft.command)
                            .placeholder("npx")
                            .small()
                            .w_fill();
                    });
                    form_fields::field(
                        ui,
                        "命令参数",
                        Some("以空格分隔，例如 -y @upstash/context7-mcp"),
                        |ui| {
                            ui.text_input(&mut self.draft.args)
                                .placeholder("-y @modelcontextprotocol/server-filesystem /path")
                                .small()
                                .w_fill();
                        },
                    );
                    form_fields::field(
                        ui,
                        "环境变量",
                        Some("每行一个 KEY=VALUE，可选"),
                        |ui| {
                            ui.textarea(&mut self.draft.env)
                                .placeholder("API_KEY=...")
                                .multiline(3)
                                .w_fill();
                        },
                    );
                }
                form_fields::field(ui, "备注说明（可选）", None, |ui| {
                    ui.text_input(&mut self.draft.description)
                        .placeholder("简要描述该 MCP 提供的工具")
                        .small()
                        .w_fill();
                });
                outcome = form_fields::footer(ui, self.error.as_deref(), "保存");
            });
        });
        match outcome {
            Some(false) => {
                ui.close_dialog(DIALOG_ID);
                None
            }
            Some(true) => match build_save(&self.draft, doc) {
                Ok(save) => {
                    self.error = None;
                    ui.close_dialog(DIALOG_ID);
                    Some(save)
                }
                Err(e) => {
                    self.error = Some(e);
                    None
                }
            },
            None => None,
        }
    }
}
