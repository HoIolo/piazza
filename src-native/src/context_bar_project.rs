use cpui::{Align, IconName, Rect, Side, Sizing, Ui};

use crate::{
    app::Piazza,
    context_bar::bar_trigger,
    sidebar_menu_ui::{check_row, menu_item, menu_sep},
    skin,
};

pub fn project_picker(app: &mut Piazza, ui: &mut Ui<'_>, name: &str) {
    let trigger = bar_trigger(ui, IconName::Folder, name, app.chat.busy());
    if app.chat.busy() {
        return;
    }
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (mut pick_cwd, mut open_other) = (None, false);
    ui.popover(&trigger)
        .side(Side::Top)
        .align(Align::Start)
        .w(280.0)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.palette_radius,
            colors.popover_shadow,
        )
        .children(|ui| {
            search_row(ui, &mut app.ctx_bar.project_search, "搜索项目");
            let kw = app.ctx_bar.project_search.trim().to_lowercase();
            ui.scroll().w_fill().max_h(260.0).children(|ui| {
                let mut shown = 0;
                for group in &app.projects.groups {
                    if !kw.is_empty()
                        && !group.name.to_lowercase().contains(&kw)
                        && !group.cwd.to_lowercase().contains(&kw)
                    {
                        continue;
                    }
                    shown += 1;
                    if check_row(
                        ui,
                        IconName::Folder,
                        &group.name,
                        None,
                        group.cwd == app.cwd,
                    )
                    .clicked()
                    {
                        pick_cwd = Some(group.cwd.clone());
                        ui.close_popover();
                    }
                }
                if shown == 0 {
                    ui.row().w_fill().py(14.0).center().children(|ui| {
                        ui.text("没有匹配的项目")
                            .text_size(13.0)
                            .text_color(colors.tertiary);
                    });
                }
            });
            menu_sep(ui);
            if menu_item(ui, IconName::FolderPlus, "添加项目", None, false).clicked() {
                open_other = true;
                ui.close_popover();
            }
        });
    if let Some(cwd) = pick_cwd {
        app.ctx_bar.project_search.clear();
        app.switch_to(cwd, None, String::new(), &ui.waker());
    } else if open_other {
        app.choose_project(ui);
    }
}

pub fn search_row(ui: &mut Ui<'_>, query: &mut String, placeholder: &str) {
    let colors = skin::palette(ui.theme().is_dark());
    let border = colors.border;
    ui.column().w_fill().pb(4.0).children(|ui| {
        ui.row()
            .w_fill()
            .px(10.0)
            .py(6.0)
            .gap(8.0)
            .items_center()
            .children(|ui| {
                ui.icon(IconName::Search)
                    .size(15)
                    .text_color(colors.tertiary)
                    .passive();
                ui.text_input(query)
                    .bare()
                    .placeholder(placeholder)
                    .w_fill();
            });
        ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
            p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), border);
        });
    });
}
