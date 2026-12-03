use std::path::Path;

use cpui::{CursorIcon, Ui};

use super::terminal_pane::Terminal;
use crate::{skin, skin_tokens::px};

impl Terminal {
    pub fn workspace_view(&mut self, ui: &mut Ui<'_>, cwd: &str) {
        let colors = skin::palette(ui.theme().is_dark());
        let title = basename_or(cwd, "Shell");
        let exited = self.is_exited();
        ui.column().fill().gap(0.0).children(|ui| {
            ui.row()
                .w_fill()
                .px(px("sp-3"))
                .py(px("sp-2"))
                .items_center()
                .children(|ui| {
                    ui.text(title)
                        .text_size(px("fs-desc"))
                        .text_color(colors.secondary)
                        .truncate();
                    ui.spacer();
                    if exited {
                        let (_, btn) = ui.row().children_with_response(|ui| {
                            ui.text("重新打开终端")
                                .text_size(px("fs-desc"))
                                .text_color(colors.blue_link);
                        });
                        if btn.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if btn.clicked() {
                            self.restart(ui, cwd);
                        }
                    }
                });
            crate::chat_ui::divider(ui, colors.border);
            ui.column()
                .fill()
                .px(px("sp-3"))
                .pb(px("sp-2"))
                .pt(px("sp-1"))
                .children(|ui| self.view(ui, cwd));
        });
    }
}

pub fn basename_or<'a>(cwd: &'a str, fallback: &'a str) -> &'a str {
    Path::new(cwd)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
}
