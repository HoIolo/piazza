use cpui::{Align, CursorIcon, IconName, Side, Ui};
use serde_json::json;

use crate::{app::Piazza, codex_icons, external, sidebar_menu_ui::menu_item, skin};

/// Exact React `SessionMenu.tsx`: 24×24 `…` trigger + `重命名会话` / `导出为 HTML` Codex popover.
pub fn render(app: &mut Piazza, ui: &mut Ui<'_>) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let open = ui.local("sess-menu-open", || false);
    let hovered = ui.local("sess-menu-hov", || false);
    let fg = if open || hovered {
        colors.primary
    } else {
        colors.secondary
    };
    let (_, more) = ui
        .row()
        .w(24.0)
        .h(24.0)
        .center()
        .rounded(6.0)
        .when(open, |c| c.bg(colors.selected))
        .hover(|s| s.bg(colors.sidebar_hover))
        .children_with_response(|ui| codex_icons::more(ui, 18.0, fg));
    ui.local_mut("sess-menu-hov", || false, |h| *h = more.hovered());
    if more.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let mut is_open = false;
    ui.popover(&more)
        .side(Side::Bottom)
        .align(Align::Start)
        .w(200.0)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.card,
            colors.popover_shadow,
        )
        .children(|ui| {
            is_open = true;
            if menu_item(ui, IconName::Edit, "重命名会话", None, false).clicked() {
                (app.rename_draft, app.renaming) = (app.session_title(), true);
                ui.close_popover();
            }
            if menu_item(ui, IconName::Download, "导出为 HTML", None, false).clicked() {
                app.chat.exported_html = None;
                app.chat
                    .send_command(json!({ "type": "export_html", "id": "export_html" }));
            }
            if let Some(path) = app.chat.exported_html.clone() {
                ui.row().w_fill().pt(4.0).children(|ui| {
                    let (_, exp) = ui
                        .row()
                        .w_fill()
                        .px(12.0)
                        .py(8.0)
                        .gap(8.0)
                        .rounded(layout.item_radius)
                        .items_center()
                        .hover(|s| s.bg(colors.hover))
                        .children_with_response(|ui| {
                            ui.icon(IconName::FolderOpen)
                                .size(14)
                                .text_color(colors.diff_add)
                                .passive();
                            ui.text("已导出，点此打开")
                                .text_size(13.0)
                                .text_color(colors.diff_add);
                        });
                    if exp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if exp.clicked() {
                        let _ = external::open_with("", &path);
                    }
                });
            }
        });
    ui.local_mut("sess-menu-open", || false, |o| *o = is_open);
}
