use cpui::{Align, CursorIcon, IconName, Side, Ui};

use crate::{
    app::Piazza,
    codex_icons, form_controls, git,
    sidebar_menu_ui::{check_row, group_label, menu_item, menu_sep},
    skin,
};

pub fn workspace_options(app: &mut Piazza, ui: &mut Ui<'_>, branch: &str) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (_, trigger) = ui
        .row()
        .w(28.0)
        .h(28.0)
        .center()
        .rounded(layout.item_radius)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| codex_icons::more(ui, 16.0, colors.secondary));
    if trigger.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let (mut checkout, mut reload, mut switched, mut open_now) = (None, false, None, false);
    ui.popover(&trigger)
        .side(Side::Top)
        .align(Align::Start)
        .w(240.0)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.palette_radius,
            colors.popover_shadow,
        )
        .children(|ui| {
            open_now = true;
            group_label(ui, "更多设置");
            if app.ctx_bar.wt_creating {
                switched = worktree_form(app, ui);
            } else if menu_item(ui, IconName::GitBranch, "新建工作树", None, false).clicked() {
                (app.ctx_bar.wt_creating, app.ctx_bar.wt_error) = (true, None);
                app.ctx_bar.wt_branch.clear();
            }
            menu_sep(ui);
            group_label(ui, &format!("分支 · {branch}"));
            (checkout, reload) = branch_items(app, ui, branch);
        });
    if !open_now {
        app.ctx_bar.wt_creating = false;
        app.ctx_bar.wt_error = None;
    }
    apply_branch_actions(app, ui, switched, checkout, reload);
}

pub fn branch_picker(app: &mut Piazza, ui: &mut Ui<'_>, branch: &str, side: Side) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let trigger = crate::context_bar::bar_trigger(ui, IconName::GitBranch, branch, false);
    let (mut checkout, mut reload) = (None, false);
    ui.popover(&trigger)
        .side(side)
        .align(Align::Start)
        .w(240.0)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.palette_radius,
            colors.popover_shadow,
        )
        .children(|ui| {
            group_label(ui, "切换 Git 分支");
            (checkout, reload) = branch_items(app, ui, branch);
        });
    apply_branch_actions(app, ui, None, checkout, reload);
}

fn branch_items(app: &mut Piazza, ui: &mut Ui<'_>, branch: &str) -> (Option<(String, bool)>, bool) {
    if app.branches_cwd != app.cwd {
        app.branches_cwd = app.cwd.clone();
        app.branches = git::list_branches(&app.cwd).unwrap_or_default();
    }
    let (mut checkout, mut reload) = (None, false);
    ui.scroll().w_fill().max_h(200.0).children(|ui| {
        for item in &app.branches {
            let active = !item.remote && item.name == branch;
            let hint = item.remote.then_some("远程");
            if check_row(ui, IconName::GitBranch, &item.name, hint, active).clicked() {
                checkout = Some((item.name.clone(), item.remote));
                ui.close_popover();
            }
        }
    });
    menu_sep(ui);
    if menu_item(ui, IconName::Refresh, "刷新分支列表", None, false).clicked() {
        reload = true;
    }
    (checkout, reload)
}

fn worktree_form(app: &mut Piazza, ui: &mut Ui<'_>) -> Option<String> {
    let err_fg = skin::palette(ui.theme().is_dark()).diff_del;
    let mut created = None;
    ui.column().w_fill().p(6.0).gap(6.0).children(|ui| {
        ui.row().w_fill().gap(6.0).items_center().children(|ui| {
            let input = form_controls::text_input(ui, &mut app.ctx_bar.wt_branch)
                .placeholder("新分支名")
                .compact()
                .show();
            let ok = input.submitted()
                || ui
                    .button("创建")
                    .primary()
                    .small()
                    .disabled(app.ctx_bar.wt_branch.trim().is_empty())
                    .clicked();
            if ok {
                match git::add_worktree(&app.cwd, app.ctx_bar.wt_branch.trim()) {
                    Ok(path) => {
                        (app.ctx_bar.wt_creating, app.ctx_bar.wt_error) = (false, None);
                        app.ctx_bar.wt_branch.clear();
                        created = Some(path);
                        ui.close_popover();
                    }
                    Err(e) => app.ctx_bar.wt_error = Some(e),
                }
            }
        });
        if let Some(err) = &app.ctx_bar.wt_error {
            ui.text(err).text_size(12.0).text_color(err_fg).w_fill();
        }
    });
    created
}

fn apply_branch_actions(
    app: &mut Piazza,
    ui: &mut Ui<'_>,
    switched: Option<String>,
    checkout: Option<(String, bool)>,
    reload: bool,
) {
    if let Some(path) = switched {
        app.ctx_bar.worktrees_cwd.clear();
        app.switch_to(path, None, String::new(), &ui.waker());
    } else if reload {
        app.branches = git::list_branches(&app.cwd).unwrap_or_default();
        app.refresh_branch(&ui.waker());
    } else if let Some((target, remote)) = checkout {
        if let Err(err) = git::checkout_branch(&app.cwd, &target, false, remote) {
            app.chat.error = Some(err);
        } else {
            app.branches_cwd.clear();
            app.refresh_branch(&ui.waker());
        }
    }
}
