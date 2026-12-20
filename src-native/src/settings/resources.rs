use crate::sidebar_icons::actions as icons;
use cpui::Ui;

use super::{
    list_primitives, primitives,
    skill_edit::SkillDialog,
    skill_row::{self, SkillRowAction},
};
use crate::{
    agent_resources::{self, SkillRecord},
    skin,
    skin_tokens::px,
};

#[derive(Default)]
pub(super) struct Resources {
    skills: Option<Vec<SkillRecord>>,
    dialog: SkillDialog,
    scope: String,
    query: String,
    status: Option<String>,
}

impl Resources {
    pub(super) fn skills(&mut self, ui: &mut Ui<'_>, cwd: &str) -> bool {
        let cwd = (!cwd.is_empty()).then_some(cwd);
        if self.skills.is_none() {
            match agent_resources::list_skills(cwd) {
                Ok(items) => self.skills = Some(items),
                Err(error) => self.status = Some(error),
            }
        }
        let scope_cur = if self.scope.is_empty() {
            "all".to_owned()
        } else {
            self.scope.clone()
        };
        ui.row()
            .w_fill()
            .pb(px("sp-4"))
            .gap(skin::layout().medium)
            .items_center()
            .children(|ui| {
                ui.row()
                    .fill()
                    .gap(skin::layout().small)
                    .items_center()
                    .children(|ui| {
                        if let Some(pick) = primitives::segmented(
                            ui,
                            &[("all", "全部"), ("global", "全局"), ("project", "当前项目")],
                            &scope_cur,
                        ) {
                            self.scope = pick.to_owned();
                        }
                        list_primitives::search_box(
                            ui,
                            &mut self.query,
                            "筛选技能...",
                            Some(260.0),
                        );
                    });
                if list_primitives::pill_button(ui, Some(icons::PLUS), "新建技能", false) {
                    self.dialog.open_new(ui);
                }
            });
        let mut changed = self.skill_list_card(ui, cwd);
        if self.dialog.ui(ui, cwd) {
            self.status = Some("已保存技能".into());
            changed = true;
        }
        if changed {
            self.skills = None;
        }
        if let Some(status) = &self.status {
            ui.text(status).w_fill().text_sm().muted();
        }
        changed
    }

    fn skill_list_card(&mut self, ui: &mut Ui<'_>, cwd: Option<&str>) -> bool {
        let all = self.skills.as_deref().unwrap_or(&[]);
        let q = self.query.trim().to_lowercase();
        let items: Vec<_> = all
            .iter()
            .filter(|s| self.scope.is_empty() || self.scope == "all" || s.scope == self.scope)
            .filter(|s| {
                q.is_empty()
                    || s.name.to_lowercase().contains(&q)
                    || s.id.to_lowercase().contains(&q)
                    || s.description.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        let (mut edit_skill, mut delete_path) = (None, None);
        primitives::card(ui, None, |ui| {
            if items.is_empty() {
                let empty = if all.is_empty() {
                    "暂无已安装的技能，点击右上角「新建技能」开始"
                } else {
                    "没有匹配的技能"
                };
                list_primitives::empty_state(ui, empty);
                return;
            }
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    primitives::divider(ui);
                }
                match skill_row::render(ui, item) {
                    Some(SkillRowAction::Edit) => edit_skill = Some(item.clone()),
                    Some(SkillRowAction::Delete) => delete_path = Some(item.dir_path.clone()),
                    None => {}
                }
            }
        });
        if let Some(skill) = edit_skill {
            self.dialog.open_edit(ui, &skill);
        }
        if let Some(dir) = delete_path {
            let res = agent_resources::delete_skill(&dir, cwd);
            let ok = res.is_ok();
            self.status = Some(res.err().unwrap_or_else(|| "已删除技能".into()));
            return ok;
        }
        false
    }
}
