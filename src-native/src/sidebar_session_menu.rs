use std::path::Path;

use cpui::{Align, IconName, Side, Ui};

use crate::{
    external,
    sidebar_menus::{menu_item, menu_sep},
    sidebar_state::SidebarState,
    sidebar_tree::TreeAction,
    skin,
};

pub fn session_menu(
    state: &mut SidebarState,
    ui: &mut Ui<'_>,
    trigger: &cpui::Response,
    key: &str,
    path: &str,
    title: &str,
    pinned: bool,
) -> Option<TreeAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut action = None;
    let mut open_now = false;
    let reveal = if cfg!(target_os = "macos") {
        "在访达中显示"
    } else {
        "在资源管理器中显示"
    };
    ui.popover(trigger)
        .side(Side::Bottom)
        .align(Align::End)
        .w(210.0)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.palette_radius,
            colors.popover_shadow,
        )
        .children(|ui| {
            open_now = true;
            let pin_label = if pinned {
                "取消置顶"
            } else {
                "置顶对话"
            };
            if menu_item(ui, IconName::Pin, pin_label, None, false).clicked() {
                action = Some(TreeAction::PinSession(path.to_owned()));
                ui.close_popover();
            }
            if menu_item(ui, IconName::Edit, "重命名", None, false).clicked() {
                action = Some(TreeAction::RenameSession(path.to_owned(), title.to_owned()));
                ui.close_popover();
            }
            if menu_item(ui, IconName::FolderOpen, reveal, None, false).clicked() {
                let dir = Path::new(path)
                    .parent()
                    .and_then(Path::to_str)
                    .unwrap_or(path);
                let _ = external::open_with("", dir);
                ui.close_popover();
            }
            if menu_item(ui, IconName::Copy, "复制会话文件路径", None, false).clicked() {
                ui.copy_text(path);
                ui.close_popover();
            }
            menu_sep(ui);
            let confirming = state.confirm_delete.as_deref() == Some(path);
            let del_label = if confirming {
                "确认删除（移到废纸篓）"
            } else {
                "删除对话"
            };
            if menu_item(ui, IconName::Trash, del_label, None, true).clicked() {
                if confirming {
                    state.confirm_delete = None;
                    action = Some(TreeAction::DeleteSession(path.to_owned()));
                    ui.close_popover();
                } else {
                    state.confirm_delete = Some(path.to_owned());
                }
            }
        });
    if open_now {
        state.next_open_menu = Some(key.to_owned());
    } else if state.confirm_delete.as_deref() == Some(path) {
        state.confirm_delete = None;
    }
    action
}
