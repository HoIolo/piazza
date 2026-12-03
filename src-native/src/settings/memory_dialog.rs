use cpui::Ui;

use super::{form_fields, memory_edit, primitives};
use crate::{form_controls, memory::MemoryItem};

pub const DIALOG_ID: &str = "settings-memory";

const CATEGORIES: [(&str, &str); 6] = [
    ("general", "通用"),
    ("preference", "偏好"),
    ("decision", "决策"),
    ("gotcha", "踩坑"),
    ("workflow", "流程"),
    ("reference", "参考"),
];

#[derive(Default)]
pub(super) struct MemoryDialog {
    editing_id: Option<String>,
    editing_title: String,
    scope: String,
    title: String,
    category: String,
    summary: String,
    tags: String,
    content: String,
    error: Option<String>,
}

impl MemoryDialog {
    pub(super) fn open_new(&mut self, ui: &mut Ui<'_>, default_scope: &str, has_cwd: bool) {
        let scope = if has_cwd && default_scope != "global" {
            "project"
        } else {
            "global"
        };
        *self = Self {
            scope: scope.into(),
            category: "general".into(),
            ..Self::default()
        };
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn open_edit(&mut self, ui: &mut Ui<'_>, item: &MemoryItem) {
        *self = Self {
            editing_id: Some(item.id.clone()),
            editing_title: item.title.clone(),
            scope: item.scope.clone(),
            title: item.title.clone(),
            category: item.category.clone(),
            summary: item.summary.clone(),
            tags: item.tags.join(", "),
            content: item.content.clone(),
            error: None,
        };
        ui.open_dialog(DIALOG_ID);
    }

    pub(super) fn ui(
        &mut self,
        ui: &mut Ui<'_>,
        cwd: Option<&str>,
        project_name: Option<&str>,
    ) -> bool {
        let heading = if self.editing_id.is_some() {
            format!("编辑记忆：{}", self.editing_title)
        } else {
            "新建记忆".into()
        };
        let proj = project_name.map_or_else(|| "当前项目".into(), |n| format!("当前项目（{n}）"));
        let mut outcome = None;
        ui.dialog(DIALOG_ID).title(&heading).children(|ui| {
            ui.column().w_fill().gap(14.0).children(|ui| {
                if self.editing_id.is_none() {
                    form_fields::field(ui, "作用范围", None, |ui| {
                        let mut opts = vec![("global", "全局（所有项目生效）")];
                        if cwd.is_some() {
                            opts.insert(0, ("project", proj.as_str()));
                        }
                        if let Some(pick) = primitives::segmented(ui, &opts, &self.scope) {
                            self.scope = pick.to_owned();
                        }
                    });
                }
                form_fields::field(ui, "标题", None, |ui| {
                    form_controls::text_input(ui, &mut self.title)
                        .placeholder("例如：统一使用 pnpm 安装依赖")
                        .autofocus()
                        .show();
                });
                form_fields::field(ui, "分类", None, |ui| {
                    let mut cur = self.category.as_str();
                    if form_controls::select(ui, &mut cur, &CATEGORIES)
                        .full_width()
                        .show()
                    {
                        self.category = cur.to_owned();
                    }
                });
                form_fields::field(
                    ui,
                    "一句话摘要",
                    Some("注入系统提示词索引时展示；留空则自动取正文首行"),
                    |ui| {
                        form_controls::text_input(ui, &mut self.summary)
                            .placeholder("可选，简明扼要概括这条记忆")
                            .show();
                    },
                );
                form_fields::field(
                    ui,
                    "标签",
                    Some("用逗号或空格分隔，例如 pnpm, build"),
                    |ui| {
                        form_controls::text_input(ui, &mut self.tags)
                            .placeholder("pnpm, build")
                            .show();
                    },
                );
                form_fields::field(ui, "记忆内容（Markdown）", None, |ui| {
                    form_controls::textarea(ui, &mut self.content)
                        .placeholder("记录偏好、架构决定、构建/测试命令或避坑经验…")
                        .rows(6)
                        .show();
                });
                outcome = form_fields::footer(ui, self.error.as_deref(), "保存");
            });
        });
        if outcome == Some(false) {
            ui.close_dialog(DIALOG_ID);
            return false;
        }
        outcome == Some(true) && self.save(ui, cwd)
    }

    fn save(&mut self, ui: &mut Ui<'_>, cwd: Option<&str>) -> bool {
        let f = (
            &*self.title,
            &*self.category,
            &*self.summary,
            &*self.tags,
            &*self.content,
        );
        match memory_edit::save_from_dialog(cwd, &self.scope, self.editing_id.clone(), f) {
            Ok(()) => {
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
