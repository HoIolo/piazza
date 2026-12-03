use cpui::{Align, CursorIcon, IconName, Side, Ui};

use super::icons;
use crate::{app::Piazza, context_bar, git, sidebar_menu_ui::group_label, skin};

/// Exact React `EnvMenu.tsx` + `EnvInfo.tsx`: 28×28 Codex `summary` icon + aligned environment card.
pub fn menu(app: &mut Piazza, ui: &mut Ui<'_>) {
    let colors = skin::palette(ui.theme().is_dark());
    let layout = skin::layout();
    let open = ui.local("env-open", || false);
    let hovered = ui.local("env-hov", || false);
    let fg = if open || hovered {
        colors.primary
    } else {
        colors.secondary
    };
    let (_, trigger) = ui
        .row()
        .w(28.0)
        .h(28.0)
        .center()
        .rounded(6.0)
        .when(open, |c| c.bg(colors.selected))
        .hover(|s| s.bg(if open { colors.selected } else { colors.hover }))
        .children_with_response(|ui| icons::summary(ui, 20.0, fg));
    ui.local_mut("env-hov", || false, |h| *h = trigger.hovered());
    if trigger.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let mut is_open = false;
    ui.popover(&trigger)
        .side(Side::Bottom)
        .align(Align::End)
        .w(260.0)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.card,
            colors.popover_shadow,
        )
        .children(|ui| {
            is_open = true;
            if app.diff_stat_cwd != app.cwd {
                app.diff_stat_cwd = app.cwd.clone();
                app.diff_stat = git::diff_stat(&app.cwd);
            }
            group_label(ui, "环境信息");
            ui.row()
                .w_fill()
                .min_h(34.0)
                .px(12.0)
                .gap(8.0)
                .items_center()
                .children(|ui| {
                    icons::diff_pm(ui, 15.0, colors.secondary);
                    ui.text("变更").text_size(13.0).text_color(colors.primary);
                    ui.spacer();
                    if let Some((add, del)) = app.diff_stat {
                        ui.row().gap(8.0).items_center().children(|ui| {
                            ui.text(format!("+{add}"))
                                .text_size(13.0)
                                .text_color(colors.diff_add);
                            ui.text(format!("-{del}"))
                                .text_size(13.0)
                                .text_color(colors.diff_del);
                        });
                    } else {
                        ui.text("非 git 目录")
                            .text_size(13.0)
                            .text_color(colors.tertiary);
                    }
                });
            ui.row()
                .w_fill()
                .min_h(34.0)
                .px(12.0)
                .gap(8.0)
                .items_center()
                .children(|ui| {
                    ui.icon(IconName::Terminal)
                        .size(15)
                        .text_color(colors.secondary)
                        .passive();
                    ui.text("本地（此计算机）")
                        .text_size(13.0)
                        .text_color(colors.primary);
                });
            if let Some(branch) = app.git_branch.clone() {
                ui.row()
                    .w_fill()
                    .min_h(34.0)
                    .px(4.0)
                    .items_center()
                    .children(|ui| context_bar::branch_picker(app, ui, &branch, Side::Bottom));
            }
        });
    ui.local_mut("env-open", || false, |o| *o = is_open);
}
