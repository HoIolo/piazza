use crate::sidebar_icons::actions as icons;
use cpui::Ui;

use super::{
    list_primitives,
    memory_dialog::MemoryDialog,
    memory_edit,
    memory_row::{self, MemoryRowAction},
    primitives,
};
use crate::{
    memory::{self, MemoryOverview},
    skin,
    skin_tokens::px,
};

#[derive(Default)]
pub(super) struct MemoryPane {
    memories: Option<MemoryOverview>,
    dialog: MemoryDialog,
    scope: String,
    query: String,
    status: Option<String>,
}

impl MemoryPane {
    pub(super) fn ui(&mut self, ui: &mut Ui<'_>, cwd: &str) -> bool {
        let cwd = (!cwd.is_empty()).then_some(cwd);
        if self.memories.is_none() {
            match memory::list(cwd) {
                Ok(overview) => self.memories = Some(overview),
                Err(error) => self.status = Some(error),
            }
        }
        let mut changed = memory_edit::settings_card(ui, self.memories.as_ref(), &mut self.status);
        let scope_cur = if self.scope.is_empty() {
            "all".to_owned()
        } else {
            self.scope.clone()
        };
        let proj_name = self.memories.as_ref().and_then(|o| o.project_name.clone());
        let proj_label = proj_name
            .as_deref()
            .map_or_else(|| "当前项目".into(), |n| format!("当前项目 ({n})"));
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
                            &[
                                ("all", "全部"),
                                ("global", "全局"),
                                ("project", &proj_label),
                            ],
                            &scope_cur,
                        ) {
                            self.scope = pick.to_owned();
                        }
                        list_primitives::search_box(
                            ui,
                            &mut self.query,
                            "筛选记忆标题、标签或正文…",
                            Some(240.0),
                        );
                    });
                if list_primitives::pill_button(ui, Some(icons::PLUS), "新建记忆", false) {
                    self.dialog.open_new(ui, &scope_cur, cwd.is_some());
                }
            });
        changed |= self.list_cards(ui, cwd);
        if self.dialog.ui(ui, cwd, proj_name.as_deref()) {
            self.memories = None;
            self.status = Some("已保存记忆".into());
            changed = true;
        }
        if let Some(status) = &self.status {
            ui.text(status).w_fill().text_sm().muted();
        }
        changed
    }

    fn list_cards(&mut self, ui: &mut Ui<'_>, cwd: Option<&str>) -> bool {
        let Some(overview) = self.memories.as_ref() else {
            return false;
        };
        let q = self.query.trim().to_lowercase();
        let items: Vec<_> = overview
            .items
            .iter()
            .filter(|i| self.scope.is_empty() || self.scope == "all" || i.scope == self.scope)
            .filter(|i| {
                q.is_empty()
                    || i.title.to_lowercase().contains(&q)
                    || i.summary.to_lowercase().contains(&q)
                    || i.content.to_lowercase().contains(&q)
                    || i.tags.iter().any(|t| t.to_lowercase().contains(&q))
            })
            .cloned()
            .collect();
        let (mut edit_item, mut delete_target) = (None, None);
        primitives::card(ui, None, |ui| {
            if items.is_empty() {
                let empty = if overview.items.is_empty() {
                    "暂无记忆条目，对话中自动提炼或点击右上角「新建记忆」"
                } else {
                    "没有匹配的记忆"
                };
                list_primitives::empty_state(ui, empty);
                return;
            }
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    primitives::divider(ui);
                }
                match memory_row::render(ui, item) {
                    Some(MemoryRowAction::Edit) => edit_item = Some(item.clone()),
                    Some(MemoryRowAction::Delete) => {
                        delete_target = Some((item.scope.clone(), item.id.clone()));
                    }
                    None => {}
                }
            }
        });
        memory_row::handoff_card(ui, &overview.handoff);
        if let Some(item) = edit_item {
            self.dialog.open_edit(ui, &item);
        }
        if let Some((scope, id)) = delete_target {
            match memory::delete(cwd, &scope, &id) {
                Ok(()) => {
                    self.memories = None;
                    self.status = Some("已删除记忆".into());
                    return true;
                }
                Err(e) => self.status = Some(e),
            }
        }
        false
    }
}
