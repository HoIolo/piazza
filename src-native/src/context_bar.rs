use std::path::Path;

use cpui::{Align, CursorIcon, IconName, Side, Ui};

pub use crate::context_bar_popovers::branch_picker;
pub use crate::context_bar_project::search_row;
use crate::{
    app::Piazza,
    context_bar_popovers::workspace_options,
    context_bar_project::project_picker,
    git::{self, Worktree},
    sidebar_menu_ui::{check_row, group_label},
    skin,
};

#[derive(Default)]
pub struct ContextBarState {
    pub worktrees_cwd: String,
    pub worktrees: Vec<Worktree>,
    pub project_search: String,
    pub wt_creating: bool,
    pub wt_branch: String,
    pub wt_error: Option<String>,
}

pub fn ui(app: &mut Piazza, ui: &mut Ui<'_>, width: f32) {
    if app.cwd.is_empty() {
        return;
    }
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let project_name = Path::new(&app.cwd)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&app.cwd)
        .to_owned();
    ui.row()
        .w((width - layout.large).max(200.0))
        .pt(layout.tiny)
        .px(layout.small)
        .pb(layout.gutter)
        .gap(layout.tiny)
        .rounded(layout.card)
        .bg(colors.context_bar)
        .children(|ui| {
            work_mode_picker(app, ui);
            project_picker(app, ui, &project_name);
            if let Some(branch) = app.git_branch.clone() {
                workspace_options(app, ui, &branch);
            }
            ui.spacer();
        });
}

fn work_mode_picker(app: &mut Piazza, ui: &mut Ui<'_>) {
    let label = app
        .ctx_bar
        .worktrees
        .iter()
        .find(|w| w.path == app.cwd && !w.is_main)
        .and_then(|w| Path::new(&w.path).file_name().and_then(|n| n.to_str()))
        .unwrap_or("此计算机")
        .to_owned();
    let trigger = bar_trigger(ui, IconName::Monitor, &label, app.chat.busy());
    if app.chat.busy() {
        return;
    }
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let mut pick_cwd = None;
    ui.popover(&trigger)
        .side(Side::Top)
        .align(Align::Start)
        .w(260.0)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.palette_radius,
            colors.popover_shadow,
        )
        .children(|ui| {
            if app.ctx_bar.worktrees_cwd != app.cwd {
                app.ctx_bar.worktrees_cwd = app.cwd.clone();
                app.ctx_bar.worktrees = git::list_worktrees(&app.cwd).unwrap_or_default();
            }
            group_label(ui, "工作模式");
            if app.ctx_bar.worktrees.is_empty() {
                if check_row(ui, IconName::Monitor, "本地", None, true).clicked() {
                    ui.close_popover();
                }
            } else {
                for tree in &app.ctx_bar.worktrees {
                    let icon = if tree.is_main {
                        IconName::Monitor
                    } else {
                        IconName::GitBranch
                    };
                    let name = if tree.is_main {
                        "本地"
                    } else {
                        Path::new(&tree.path)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(&tree.path)
                    };
                    let hint = (!tree.branch.is_empty()).then_some(tree.branch.as_str());
                    if check_row(ui, icon, name, hint, tree.path == app.cwd).clicked() {
                        pick_cwd = Some(tree.path.clone());
                        ui.close_popover();
                    }
                }
            }
        });
    if let Some(cwd) = pick_cwd {
        app.switch_to(cwd, None, String::new(), &ui.waker());
    }
}

pub fn bar_trigger(ui: &mut Ui<'_>, icon: IconName, label: &str, disabled: bool) -> cpui::Response {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (_, resp) = ui
        .row()
        .h(28.0)
        .px(layout.small)
        .gap(layout.small)
        .rounded(layout.item_radius)
        .items_center()
        .hover(|s| s.bg(colors.hover))
        .disabled(disabled)
        .children_with_response(|ui| {
            ui.icon(icon)
                .size(15)
                .text_color(colors.secondary)
                .passive();
            ui.text(label)
                .text_size(13.0)
                .text_color(colors.primary)
                .truncate();
        });
    if !disabled && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp
}
