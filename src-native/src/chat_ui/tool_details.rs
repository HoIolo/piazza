use cpui::{IconName, Ui};

use super::{
    state::UiState,
    tool_format::{ToolKind, tool_kind, tool_title},
    tool_scroll,
    types::ToolExec,
};
use crate::{skin, skin_tokens::px};

pub fn render_details(ui: &mut Ui<'_>, state: &mut UiState, exec: &ToolExec) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let command = exec
        .command_arg
        .as_deref()
        .filter(|_| tool_kind(&exec.name) == ToolKind::Command);
    let args = command.unwrap_or(if exec.args_json.is_empty() {
        "{}"
    } else {
        &exec.args_json
    });
    let hover_key = format!("tool-details:{}", exec.id);
    let hovered = state.is_hovered(&hover_key);
    let (_, card) = ui
        .column()
        .w_fill()
        .py(layout.small)
        .children_with_response(|ui| {
            ui.column()
                .w_fill()
                .rounded(layout.card)
                .border(1, colors.border_subtle)
                .bg(colors.code)
                .children(|ui| {
                    render_command(ui, state, exec, args, command.is_some(), hovered);
                    if !exec.output.is_empty() {
                        ui.stack().w_fill().children(|ui| {
                            let (_, scroll) = ui
                                .scroll()
                                .w_fill()
                                .max_h(144.0)
                                .p(layout.small)
                                .children_with_response(|ui| {
                                    ui.scroll().flex_row().w_fill().children(|ui| {
                                        ui.text(&exec.output)
                                            .mono()
                                            .font_medium()
                                            .text_size(px("fs-desc"))
                                            .text_color(colors.tertiary)
                                            .preformatted()
                                            .selectable();
                                    });
                                });
                            tool_scroll::fade_edges_in_stack(
                                ui,
                                &scroll,
                                layout.medium,
                                colors.code,
                                1.0,
                            );
                        });
                    }
                    render_status(ui, exec);
                });
        });
    state.track_hover(ui, card.rect(), hover_key);
}

fn render_command(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    exec: &ToolExec,
    args: &str,
    command: bool,
    hovered: bool,
) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.row()
        .w_fill()
        .pt(layout.small)
        .px(layout.small)
        .gap(layout.small)
        .items_start()
        .children(|ui| {
            ui.scroll().w_fill().max_h(120.0).children(|ui| {
                ui.row().w_fill().gap(layout.small).children(|ui| {
                    if command {
                        ui.text("$")
                            .mono()
                            .text_size(px("fs-desc"))
                            .text_color(colors.tertiary)
                            .no_shrink();
                    }
                    ui.text(args)
                        .mono()
                        .text_size(px("fs-desc"))
                        .text_color(colors.tertiary)
                        .w_fill()
                        .selectable();
                });
            });
            super::tool_copy::render(ui, state, exec, args, hovered);
        });
}

fn render_status(ui: &mut Ui<'_>, exec: &ToolExec) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let fg = if exec.is_error {
        colors.error
    } else {
        colors.tertiary
    };
    ui.row()
        .w_fill()
        .px(layout.small)
        .py(layout.tiny)
        .items_center()
        .children(|ui| {
            ui.text(tool_title(&exec.name))
                .text_size(px("fs-code"))
                .text_color(fg);
            ui.spacer();
            ui.row().gap(layout.tiny).items_center().children(|ui| {
                if !exec.running {
                    let icon = if exec.is_error {
                        IconName::Alert
                    } else {
                        IconName::Check
                    };
                    ui.icon(icon).size(12).text_color(fg).passive();
                }
                let status = if exec.running {
                    "执行中"
                } else if exec.is_error {
                    "执行失败"
                } else {
                    "执行完成"
                };
                ui.text(status).text_size(px("fs-code")).text_color(fg);
            });
        });
}
