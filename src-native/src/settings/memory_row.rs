use std::path::Path;

use cpui::{IconName, Ui};

use super::{list_primitives, primitives};
use crate::{
    external,
    memory::{MemoryHandoff, MemoryItem},
    skin,
    skin_tokens::px,
};

pub(super) enum MemoryRowAction {
    Edit,
    Delete,
}

pub(super) fn render(ui: &mut Ui<'_>, item: &MemoryItem) -> Option<MemoryRowAction> {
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
                    ui.text(&item.title)
                        .text_size(px("fs-body"))
                        .font_medium()
                        .text_color(colors.primary);
                    list_primitives::badge(ui, if is_proj { "项目" } else { "全局" }, is_proj);
                    list_primitives::badge(ui, category_label(&item.category), false);
                });
            if !item.summary.is_empty() {
                ui.text(&item.summary)
                    .text_size(px("fs-desc"))
                    .text_color(colors.secondary)
                    .w_fill();
            }
            if !item.tags.is_empty() || !item.updated_at.is_empty() {
                ui.row().w_fill().gap(4.0).items_center().children(|ui| {
                    for tag in &item.tags {
                        list_primitives::tag_chip(
                            ui,
                            &format!("#{tag}"),
                            colors.tertiary,
                            colors.hover,
                        );
                    }
                    ui.spacer();
                    if let Some(date) = item.updated_at.get(..16) {
                        ui.text(date.replace('T', " "))
                            .text_size(11.0)
                            .text_color(colors.tertiary)
                            .no_shrink();
                    }
                });
            }
        },
        |ui| {
            if list_primitives::icon_action(ui, IconName::Edit, "编辑记忆", false) {
                act = Some(MemoryRowAction::Edit);
            }
            if list_primitives::icon_action(ui, IconName::FolderOpen, "打开目录", false) {
                let dir = Path::new(&item.file_path)
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|| item.file_path.clone());
                let _ = external::open_with("", &dir);
            }
            if list_primitives::icon_action(ui, IconName::Trash, "删除记忆", true) {
                act = Some(MemoryRowAction::Delete);
            }
        },
    );
    act
}

pub(super) fn handoff_card(ui: &mut Ui<'_>, handoff: &Option<MemoryHandoff>) {
    let Some(h) = handoff else {
        return;
    };
    let colors = skin::palette(ui.theme().is_dark());
    primitives::card(ui, Some("最近项目交接"), |ui| {
        ui.column()
            .w_fill()
            .p(skin::layout().gutter)
            .gap(8.0)
            .children(|ui| {
                ui.column()
                    .w_fill()
                    .p(skin::layout().medium)
                    .rounded(skin::layout().item_radius)
                    .bg(colors.hover)
                    .children(|ui| {
                        ui.text(&h.content)
                            .text_size(px("fs-desc"))
                            .text_color(colors.secondary)
                            .w_fill()
                            .selectable();
                    });
            });
    });
}

pub(super) fn format_dream(dream: Option<&crate::memory::MemoryDreamState>) -> String {
    if let Some(d) = dream
        && let Some(at) = d.last_run_at.as_deref()
    {
        let day = at.get(..16).unwrap_or(at).replace('T', " ");
        let tail = if d.last_summary.is_empty() {
            ""
        } else {
            " · "
        };
        return format!("上次整理：{day} UTC{tail}{}", d.last_summary);
    }
    "记忆达到 8 条且累计满 5 次会话 / 24h 后自动后台合并重复项与过时条目".into()
}

fn category_label(cat: &str) -> &'static str {
    match cat {
        "preference" => "偏好",
        "decision" => "决策",
        "gotcha" => "踩坑",
        "workflow" => "流程",
        "reference" => "参考",
        _ => "通用",
    }
}
