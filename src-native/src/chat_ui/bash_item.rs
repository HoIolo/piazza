use cpui::Ui;

use super::types::Message;
use crate::skin;

/// Exact React `BashExecutionItem.tsx`: `$ command` + 144px mono output + truncation note.
pub fn render(ui: &mut Ui<'_>, msg: &Message) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let failed = msg.exit_code.unwrap_or(0) != 0;
    let border = if failed {
        colors.diff_del
    } else {
        colors.border_subtle
    };
    let cmd = msg.command.as_deref().unwrap_or("");
    ui.column().w_fill().py(layout.small).children(|ui| {
        ui.column()
            .w_fill()
            .rounded(layout.card)
            .border(1, border)
            .bg(colors.code)
            .children(|ui| {
                ui.row().w_fill().p(layout.small).gap(6.0).children(|ui| {
                    ui.text("$")
                        .mono()
                        .text_size(13.0)
                        .text_color(colors.tertiary);
                    ui.text(cmd)
                        .mono()
                        .text_size(13.0)
                        .text_color(colors.tertiary)
                        .w_fill()
                        .selectable();
                });
                if !msg.text.is_empty() {
                    super::divider(ui, colors.border_subtle);
                    ui.scroll()
                        .w_fill()
                        .max_h(144.0)
                        .p(layout.small)
                        .children(|ui| {
                            ui.text(&msg.text)
                                .mono()
                                .text_size(13.0)
                                .text_color(colors.tertiary)
                                .w_fill()
                                .selectable();
                        });
                }
                if msg.truncated {
                    super::divider(ui, colors.border_subtle);
                    ui.row()
                        .w_fill()
                        .px(layout.small)
                        .py(layout.tiny)
                        .children(|ui| {
                            ui.text("输出过长已截断")
                                .text_size(12.0)
                                .text_color(colors.tertiary);
                        });
                }
            });
    });
}
