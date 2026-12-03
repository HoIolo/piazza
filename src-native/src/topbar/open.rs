use cpui::{Align, CursorIcon, IconName, Side, Ui};

use super::icons;
use crate::{app::Piazza, external, sidebar_menu_ui::check_row, skin};

/// Exact React `OpenLocationButton.tsx`: 28×28 folder + 18×28 caret split button + Codex popover.
pub fn button(app: &mut Piazza, ui: &mut Ui<'_>) {
    let colors = skin::palette(ui.theme().is_dark());
    let layout = skin::layout();
    let open = ui.local("olb-open", || false);
    let main_hov = ui.local("olb-mhov", || false);
    let caret_hov = ui.local("olb-chov", || false);
    let main_fg = if main_hov {
        colors.primary
    } else {
        colors.secondary
    };
    let caret_fg = if open || caret_hov {
        colors.primary
    } else {
        colors.secondary
    };
    let (mut chosen, mut is_open) = (None, false);
    ui.row().h(28.0).gap(0.0).items_center().children(|ui| {
        let (_, main) = ui
            .row()
            .w(28.0)
            .h(28.0)
            .center()
            .rounded(layout.item_radius)
            .hover(|s| s.bg(colors.sidebar_hover))
            .children_with_response(|ui| icons::folder(ui, 18.0, main_fg));
        ui.local_mut("olb-mhov", || false, |h| *h = main.hovered());
        if main.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if main.clicked() {
            let path = app
                .external_apps
                .get(app.preferred_app)
                .map(|a| a.path.as_str())
                .unwrap_or("");
            let _ = external::open_with(path, &app.cwd);
        }
        let (_, caret) = ui
            .row()
            .w(18.0)
            .h(28.0)
            .center()
            .rounded(layout.item_radius)
            .when(open, |c| c.bg(colors.sidebar_hover))
            .hover(|s| s.bg(colors.sidebar_hover))
            .children_with_response(|ui| icons::chevron_down(ui, 12.0, caret_fg));
        ui.local_mut("olb-chov", || false, |h| *h = caret.hovered());
        if caret.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        ui.popover(&caret)
            .side(Side::Bottom)
            .align(Align::End)
            .w(190.0)
            .menu_panel(
                colors.popover_bg,
                colors.popover_border,
                layout.card,
                colors.popover_shadow,
            )
            .children(|ui| {
                is_open = true;
                ui.scroll().w_fill().max_h(280.0).children(|ui| {
                    for (idx, ext) in app.external_apps.iter().enumerate() {
                        if check_row(
                            ui,
                            IconName::ExternalLink,
                            &ext.name,
                            None,
                            idx == app.preferred_app,
                        )
                        .clicked()
                        {
                            chosen = Some(idx);
                            ui.close_popover();
                        }
                    }
                });
            });
    });
    ui.local_mut("olb-open", || false, |o| *o = is_open);
    if let Some(idx) = chosen {
        app.preferred_app = idx;
        let _ = external::open_with(&app.external_apps[idx].path, &app.cwd);
    }
}
