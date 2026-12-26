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

#[cfg(all(test, windows))]
#[test]
#[ignore = "requires an empty, isolated PIAZZA_DATA_DIR under the temp directory"]
fn skill_row_delete_refreshes_list_and_preserves_files() {
    use cpui::{App, Context, Offscreen};
    struct Scene(Resources);
    impl App for Scene {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.column().fill().children(|ui| {
                self.0.skills(ui, "");
            });
        }
    }
    let root = std::path::PathBuf::from(std::env::var_os("PIAZZA_DATA_DIR").unwrap())
        .canonicalize()
        .unwrap();
    assert!(root.starts_with(std::env::temp_dir().canonicalize().unwrap()));
    assert!(std::fs::read_dir(&root).unwrap().next().is_none());
    let agent = root.join("agent");
    let skill = agent.join("skills/sdd-frontend");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "isolated test").unwrap();
    let mut scene = Scene(Resources::default());
    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(960., 540., 1.).unwrap();
    for _ in 0..4 {
        ctx.frame(&mut target, &mut scene);
    }
    assert_eq!(scene.0.skills.as_ref().unwrap().len(), 1);
    let b = ctx
        .accessibility()
        .nodes
        .iter()
        .find_map(|(_, n)| {
            (n.label() == Some("删除技能"))
                .then(|| n.bounds())
                .flatten()
        })
        .unwrap();
    ctx.input.pointer = Some((((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32));
    ctx.frame(&mut target, &mut scene);
    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.frame(&mut target, &mut scene);
    ctx.input.down = false;
    ctx.input.released = true;
    ctx.frame(&mut target, &mut scene);
    ctx.frame(&mut target, &mut scene);
    assert_eq!(scene.0.status.as_deref(), Some("已删除技能"));
    assert!(scene.0.skills.as_ref().unwrap().is_empty());
    let backup = std::fs::read_dir(agent.join(".Trash"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(
        std::fs::read_to_string(backup.join("sdd-frontend/SKILL.md")).unwrap(),
        "isolated test"
    );
}
