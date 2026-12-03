use cpui::{IconName, Ui};

use super::list_primitives;
use crate::{agent_resources::SkillRecord, external, skin, skin_tokens::px};

pub(super) enum SkillRowAction {
    Edit,
    Delete,
}

pub(super) fn render(ui: &mut Ui<'_>, item: &SkillRecord) -> Option<SkillRowAction> {
    let colors = skin::palette(ui.theme().is_dark());
    let is_proj = item.scope == "project";
    let mut act = None;
    list_primitives::list_row(
        ui,
        |ui| {
            ui.row()
                .gap(skin::layout().small)
                .items_center()
                .children(|ui| {
                    ui.text(&item.name)
                        .text_size(px("fs-body"))
                        .font_medium()
                        .text_color(colors.primary);
                    list_primitives::badge(ui, if is_proj { "项目" } else { "全局" }, is_proj);
                    if item.is_symlink {
                        list_primitives::badge(ui, "软链接", false);
                    }
                });
            if !item.description.is_empty() {
                ui.text(&item.description)
                    .text_size(px("fs-desc"))
                    .text_color(colors.secondary)
                    .w_fill();
            }
            ui.text(&item.file_path)
                .mono()
                .text_size(px("fs-code"))
                .text_color(colors.tertiary)
                .truncate()
                .w_fill();
        },
        |ui| {
            if list_primitives::icon_action(ui, IconName::Edit, "编辑 SKILL.md", false) {
                act = Some(SkillRowAction::Edit);
            }
            if list_primitives::icon_action(ui, IconName::FolderOpen, "打开目录", false) {
                let _ = external::open_with("", &item.dir_path);
            }
            if list_primitives::icon_action(ui, IconName::Trash, "删除技能", true) {
                act = Some(SkillRowAction::Delete);
            }
        },
    );
    act
}
