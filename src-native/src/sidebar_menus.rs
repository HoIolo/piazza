use cpui::{Align, IconName, Side, Ui};

pub use crate::sidebar_menu_ui::{compose_action, icon_action, menu_item, menu_sep, more_action};
pub use crate::sidebar_session_menu::session_menu;
use crate::{
    external, form_controls, git, sidebar_state::SidebarState, sidebar_tree::TreeAction, skin,
};

pub fn project_menu(
    state: &mut SidebarState,
    ui: &mut Ui<'_>,
    trigger: &cpui::Response,
    key: &str,
    cwd: &str,
    pinned: bool,
) -> Option<TreeAction> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut action = None;
    let mut open_now = false;
    let reveal = if cfg!(target_os = "macos") {
        "在 Finder 中显示"
    } else {
        "在资源管理器中显示"
    };
    ui.popover(trigger)
        .side(Side::Bottom)
        .align(Align::Start)
        .w(220.0)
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
                "置顶项目"
            };
            if menu_item(ui, IconName::Pin, pin_label, None, false).clicked() {
                action = Some(TreeAction::PinProject(cwd.to_owned()));
                ui.close_popover();
            }
            if menu_item(ui, IconName::Folder, reveal, None, false).clicked() {
                let _ = external::open_with("", cwd);
                ui.close_popover();
            }
            if state.worktree_cwd.as_deref() == Some(cwd) {
                if let Some(created) = worktree_form(state, ui, cwd) {
                    action = Some(created);
                }
            } else if menu_item(ui, IconName::GitBranch, "创建永久工作树", None, false).clicked()
            {
                state.worktree_cwd = Some(cwd.to_owned());
                state.worktree_branch.clear();
                state.worktree_error = None;
            }
            menu_sep(ui);
            if menu_item(ui, IconName::Close, "从列表移除", None, false).clicked() {
                action = Some(TreeAction::HideProject(cwd.to_owned()));
                ui.close_popover();
            }
            if let Some(err) = &state.worktree_error {
                ui.row()
                    .w_fill()
                    .px(8.0)
                    .py(6.0)
                    .rounded(8.0)
                    .bg(colors.diff_del.alpha(0.08))
                    .children(|ui| {
                        ui.text(err)
                            .text_size(13.0)
                            .text_color(colors.diff_del)
                            .w_fill();
                    });
            }
        });
    if open_now {
        state.next_open_menu = Some(key.to_owned());
    } else if state.worktree_cwd.as_deref() == Some(cwd) {
        state.worktree_cwd = None;
        state.worktree_error = None;
    }
    action
}

fn worktree_form(state: &mut SidebarState, ui: &mut Ui<'_>, cwd: &str) -> Option<TreeAction> {
    let mut created = None;
    ui.row()
        .w_fill()
        .px(8.0)
        .py(4.0)
        .gap(8.0)
        .items_center()
        .children(|ui| {
            let input = form_controls::text_input(ui, &mut state.worktree_branch)
                .placeholder("新分支名")
                .compact()
                .show();
            let confirm = input.submitted()
                || ui
                    .button("创建")
                    .primary()
                    .small()
                    .disabled(state.worktree_branch.trim().is_empty())
                    .clicked();
            if confirm {
                match git::add_worktree(cwd, state.worktree_branch.trim()) {
                    Ok(path) => {
                        state.worktree_cwd = None;
                        state.worktree_branch.clear();
                        state.worktree_error = None;
                        created = Some(TreeAction::Switch(path, None, String::new()));
                        ui.close_popover();
                    }
                    Err(e) => state.worktree_error = Some(e),
                }
            }
        });
    created
}
