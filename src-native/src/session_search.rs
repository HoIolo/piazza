use cpui::{IconName, Ui};

use crate::{
    app::Piazza,
    form_controls,
    palette_actions::{self, PaletteAction},
    skin,
};

pub fn ui(app: &mut Piazza, ui: &mut Ui<'_>) {
    let mut picked: Option<PaletteAction> = None;
    let dark = ui.theme().is_dark();
    ui.dialog("sessions-search")
        .title("命令面板")
        .children(|ui| {
            form_controls::text_input(ui, &mut app.search)
                .placeholder("搜索命令、会话或项目…")
                .icon(crate::sidebar_icons::actions::SEARCH)
                .clearable()
                .autofocus()
                .show();
            let q = app.search.trim().to_lowercase();
            let layout = skin::layout();
            let colors = skin::palette(dark);
            ui.scroll().w_fill().h(320).gap(2.0).children(|ui| {
                let cmds = [
                    ("新建对话", "Ctrl+N", IconName::Edit, PaletteAction::NewChat),
                    (
                        "打开项目目录",
                        "Ctrl+O",
                        IconName::FolderPlus,
                        PaletteAction::OpenProject,
                    ),
                    (
                        if dark {
                            "切换到浅色外观"
                        } else {
                            "切换到深色外观"
                        },
                        "",
                        IconName::Sun,
                        PaletteAction::ToggleTheme,
                    ),
                    (
                        "切换底部终端",
                        "Ctrl+T",
                        IconName::PanelBottom,
                        PaletteAction::ToggleTerminal,
                    ),
                    (
                        "切换右侧工作区",
                        "Ctrl+\\",
                        IconName::PanelRight,
                        PaletteAction::ToggleRightPanel,
                    ),
                    (
                        "打开 / 关闭任务工作台",
                        "",
                        IconName::Layers,
                        PaletteAction::ToggleWorkbench,
                    ),
                    (
                        "打开设置",
                        "Ctrl+,",
                        IconName::Settings,
                        PaletteAction::OpenSettings,
                    ),
                ];
                let shown: Vec<_> = cmds
                    .into_iter()
                    .filter(|(label, _, _, _)| q.is_empty() || label.to_lowercase().contains(&q))
                    .collect();
                if !shown.is_empty() {
                    ui.menu_label("快捷命令");
                    for (label, hint, icon, action) in shown {
                        if palette_actions::palette_row(ui, icon, label, hint, false) {
                            picked = Some(action);
                        }
                    }
                }
                ui.menu_label("会话历史");
                let mut any = false;
                for group in &app.projects.groups {
                    for session in &group.sessions {
                        if !q.is_empty()
                            && !session.title.to_lowercase().contains(&q)
                            && !group.name.to_lowercase().contains(&q)
                        {
                            continue;
                        }
                        any = true;
                        ui.key(&session.path, |ui| {
                            if palette_actions::palette_row(
                                ui,
                                IconName::Folder,
                                &session.title,
                                &group.name,
                                false,
                            ) {
                                picked = Some(PaletteAction::Jump(
                                    group.cwd.clone(),
                                    session.path.clone(),
                                    session.title.clone(),
                                ));
                            }
                        });
                    }
                }
                if !any {
                    ui.row().px(layout.small).py(layout.small).children(|ui| {
                        ui.text("没有匹配的会话")
                            .text_sm()
                            .text_color(colors.tertiary);
                    });
                }
            });
        });
    if let Some(action) = picked {
        ui.close_dialog("sessions-search");
        app.search.clear();
        palette_actions::apply(app, ui, action, dark);
    }
}
