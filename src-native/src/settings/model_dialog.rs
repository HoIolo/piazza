use cpui::Ui;
use serde_json::Value;

use super::{
    form_fields::{self, API_OPTIONS},
    model_draft::{ModelDraft, ModelSave, build_save, from_value},
    primitives,
};
use crate::form_controls;

pub const DIALOG_ID: &str = "settings-model";

#[derive(Default)]
pub(super) struct ModelDialog {
    draft: ModelDraft,
    error: Option<String>,
}

impl ModelDialog {
    pub(super) fn open_new(&mut self, ui: &mut Ui<'_>, provider_key: &str) {
        self.draft = ModelDraft {
            provider_key: provider_key.to_owned(),
            ctx_mode: "200k".into(),
            ..ModelDraft::default()
        };
        self.error = None;
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn open_edit(&mut self, ui: &mut Ui<'_>, provider_key: &str, idx: usize, m: &Value) {
        self.draft = from_value(provider_key, idx, m);
        self.error = None;
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn ui(&mut self, ui: &mut Ui<'_>, doc: &Value) -> Option<ModelSave> {
        let title = if self.draft.index.is_some() {
            "编辑模型"
        } else {
            "添加模型"
        };
        let mut outcome = None;
        let api_opts = [
            ("", "跟随 Provider"),
            API_OPTIONS[0],
            API_OPTIONS[1],
            API_OPTIONS[2],
            API_OPTIONS[3],
        ];
        ui.dialog(DIALOG_ID).title(title).children(|ui| {
            ui.column().w_fill().gap(14.0).children(|ui| {
                form_fields::field(
                    ui,
                    "模型 ID",
                    Some("请求时发给 API 的名字，须与服务端一致"),
                    |ui| {
                        form_controls::text_input(ui, &mut self.draft.id)
                            .placeholder("如 claude-opus-5")
                            .autofocus()
                            .show();
                    },
                );
                form_fields::field(ui, "显示名称", None, |ui| {
                    form_controls::text_input(ui, &mut self.draft.name)
                        .placeholder("留空则显示模型 ID")
                        .show();
                });
                form_fields::field(ui, "上下文窗口", None, |ui| {
                    let opts = [
                        ("128k", "128k"),
                        ("200k", "200k"),
                        ("500k", "500k"),
                        ("1M", "1M"),
                        ("custom", "自定义"),
                    ];
                    if let Some(pick) = primitives::segmented(ui, &opts, &self.draft.ctx_mode) {
                        self.draft.ctx_mode = pick.to_owned();
                    }
                    if self.draft.ctx_mode == "custom" {
                        form_controls::text_input(ui, &mut self.draft.ctx_custom)
                            .placeholder("例如 256000")
                            .show();
                    }
                });
                form_fields::field(ui, "最大输出 token", None, |ui| {
                    form_controls::text_input(ui, &mut self.draft.max_tokens)
                        .placeholder("留空则按 16k 算")
                        .show();
                });
                form_fields::inline_field(ui, "支持推理", |ui| {
                    ui.switch(&mut self.draft.reasoning, "")
                        .aria_label("支持推理");
                });
                super::thinking::render(ui, &mut self.draft);
                form_fields::inline_field(ui, "支持图片输入", |ui| {
                    ui.switch(&mut self.draft.has_image, "")
                        .aria_label("支持图片输入");
                });
                form_fields::field(
                    ui,
                    "API 类型",
                    Some("一般跟随 Provider，只有个别模型走不同接口时才改"),
                    |ui| {
                        let mut cur = self.draft.api.as_str();
                        if form_controls::select(ui, &mut cur, &api_opts)
                            .full_width()
                            .show()
                        {
                            self.draft.api = cur.to_owned();
                        }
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
