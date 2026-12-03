use cpui::Ui;

use super::{form_fields, primitives};
use crate::{
    agent_resources::{self, SkillRecord},
    form_controls,
};

pub const DIALOG_ID: &str = "settings-skill";

const DEFAULT_TEMPLATE: &str = "---\nname: my-skill\ndescription: 简要描述该技能的用途与触发时机\n---\n\n# 技能说明\n\n在此编写具体的操作步骤与规范。\n";

#[derive(Default)]
pub(super) struct SkillDialog {
    editing_name: Option<String>,
    scope: String,
    slug: String,
    content: String,
    error: Option<String>,
}

impl SkillDialog {
    pub(super) fn open_new(&mut self, ui: &mut Ui<'_>) {
        *self = Self {
            editing_name: None,
            scope: "global".into(),
            slug: String::new(),
            content: DEFAULT_TEMPLATE.into(),
            error: None,
        };
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn open_edit(&mut self, ui: &mut Ui<'_>, skill: &SkillRecord) {
        *self = Self {
            editing_name: Some(skill.name.clone()),
            scope: skill.scope.clone(),
            slug: skill.id.clone(),
            content: skill.content.clone(),
            error: None,
        };
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn ui(&mut self, ui: &mut Ui<'_>, cwd: Option<&str>) -> bool {
        let is_editing = self.editing_name.is_some();
        let title = self
            .editing_name
            .as_deref()
            .map_or_else(|| "新建技能".into(), |n| format!("编辑技能：{n}"));
        let mut outcome = None;
        ui.dialog(DIALOG_ID).title(&title).children(|ui| {
            ui.column().w_fill().gap(14.0).children(|ui| {
                if !is_editing {
                    form_fields::field(ui, "作用范围", None, |ui| {
                        let mut opts = vec![("global", "全局")];
                        if cwd.is_some() {
                            opts.push(("project", "当前项目 (.pi/skills)"));
                        }
                        if let Some(pick) = primitives::segmented(ui, &opts, &self.scope) {
                            self.scope = pick.to_owned();
                        }
                    });
                }
                form_fields::field(
                    ui,
                    "技能目录名",
                    Some("仅支持英文字母、数字、连字符与下划线，例如 code-review"),
                    |ui| {
                        let input = form_controls::text_input(ui, &mut self.slug)
                            .placeholder("my-skill")
                            .disabled(is_editing);
                        if !is_editing {
                            input.autofocus().show();
                        } else {
                            input.show();
                        }
                    },
                );
                form_fields::field(ui, "SKILL.md 内容", None, |ui| {
                    form_controls::textarea(ui, &mut self.content)
                        .rows(10)
                        .show();
                });
                outcome = form_fields::footer(ui, self.error.as_deref(), "保存");
            });
        });
        match outcome {
            Some(false) => {
                ui.close_dialog(DIALOG_ID);
                false
            }
            Some(true) => self.save(ui, cwd),
            None => false,
        }
    }

    fn save(&mut self, ui: &mut Ui<'_>, cwd: Option<&str>) -> bool {
        let slug = self.slug.trim();
        if slug.is_empty() {
            self.error = Some("技能目录名不能为空".into());
            return false;
        }
        match agent_resources::save_skill(&self.scope, cwd, slug, &self.content) {
            Ok(_) => {
                self.error = None;
                ui.close_dialog(DIALOG_ID);
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }
}
