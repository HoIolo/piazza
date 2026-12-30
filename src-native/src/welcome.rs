pub(crate) mod mascot;
pub(crate) mod pet;
pub(crate) mod sprites;
#[cfg(test)]
mod tests;

use std::path::Path;

use cpui::{CursorIcon, Font, IconName, Ui};

use crate::{app::Piazza, skin};

const SUGGESTIONS: [(IconName, &str, &str); 4] = [
    (
        IconName::Compass,
        "探索并理解代码",
        "帮我探索并理解这个代码库的结构",
    ),
    (
        IconName::Wrench,
        "构建新功能、应用或工具",
        "我想构建一个新功能",
    ),
    (
        IconName::Refresh,
        "审查代码并提出修改建议",
        "审查当前改动并提出修改建议",
    ),
    (IconName::Bug, "修复问题和失败", "帮我定位并修复当前的问题"),
];

pub fn ui(app: &mut Piazza, ui: &mut Ui<'_>, width: f32) {
    let layout = skin::layout();
    let theme = ui.theme();
    let palette = skin::palette(theme.is_dark());
    let project = Path::new(&app.cwd)
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned);
    let mascot_size = (ui.window_size().1 * 0.13).clamp(68.0, 100.0);
    ui.column()
        .w(width)
        .h_fill()
        .items_center()
        .justify_center()
        .gap(layout.large)
        .children(|ui| {
            let visible = !app.settings.open && !crate::dialogs::covered(ui);
            mascot::show(ui, mascot_size, visible);
            project_heading(ui, width, project.as_deref(), false);
            if project.is_none() {
                if ui
                    .button("打开项目")
                    .icon(IconName::FolderPlus)
                    .outline()
                    .clicked()
                {
                    app.choose_project(ui);
                }
                return;
            }
            let count = if width >= 680.0 { 4 } else { 2 };
            let card_row_w = if count == 2 { width.min(620.0) } else { width };
            let card_w = (card_row_w - (count - 1) as f32 * layout.medium) / count as f32;
            ui.row().w(card_row_w).gap(layout.medium).children(|ui| {
                for (index, (icon, label, prompt)) in SUGGESTIONS.iter().take(count).enumerate() {
                    let (_, card) = ui
                        .column()
                        .w(card_w)
                        .h(108.0)
                        .p(layout.gutter)
                        .gap(layout.medium)
                        .justify_between()
                        .rounded(layout.card)
                        .border(1, palette.border)
                        .bg(palette.surface)
                        .shadow_sm()
                        .hover(|s| s.bg(palette.hover).border(1, palette.border_strong))
                        .children_with_response(|ui| {
                            ui.icon(*icon)
                                .size(20)
                                .text_color(skin::suggestion_colors()[index]);
                            ui.text(*label)
                                .text_size(13.5)
                                .text_color(palette.primary)
                                .w_fill();
                        });
                    if card.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if card.clicked() {
                        app.chat.draft = (*prompt).into();
                    }
                }
            });
        });
}

pub(crate) fn project_heading(ui: &mut Ui<'_>, width: f32, project: Option<&str>, parallel: bool) {
    use crate::skin_tokens::px;
    let layout = skin::layout();
    let palette = skin::palette(ui.theme().is_dark());
    let size = ui.theme().font_size_title;
    let suffix = if parallel {
        "并行完成什么？"
    } else {
        "内开发什么？"
    };
    let full = project.map_or_else(
        || "想让 Piazza 做什么？".to_owned(),
        |name| format!("要在 {name} {suffix}"),
    );
    let compact =
        ui.text_width(Font::ui(size), &full) + layout.gutter > width || width < size * 15.;
    let title = match (project, compact, parallel) {
        (Some(_), true, true) => "想并行完成什么？",
        (Some(_), true, false) => "今天想开发什么？",
        _ => &full,
    };
    let font = if compact {
        px("fs-settings-page").min(size)
    } else {
        size
    };
    let scale = ((width - layout.small) / ui.text_width(Font::ui(font), title).max(1.)).min(1.);
    ui.column().w(width).items_center().children(|ui| {
        ui.text(title)
            .font_normal()
            .text_size(font * scale)
            .text_align(cpui::Align::Center)
            .w_fill()
            .text_color(palette.primary);
        if let Some(name) = project {
            ui.reveal_height(
                "welcome-project",
                compact,
                crate::chat_ui::motion::ease,
                |ui| {
                    let label = px("fs-body");
                    let name_width = ui
                        .text_width(Font::ui(label), name)
                        .min((width - layout.gutter * 2. - label).max(0.));
                    ui.row()
                        .w_fill()
                        .pt(layout.small)
                        .items_center()
                        .justify_center()
                        .gap(layout.tiny)
                        .children(|ui| {
                            ui.icon(IconName::Folder)
                                .size(label)
                                .text_color(palette.secondary)
                                .passive();
                            ui.text(name)
                                .text_size(label)
                                .w(name_width + layout.tiny)
                                .truncate()
                                .text_color(palette.secondary)
                                .tooltip(name);
                        });
                },
            );
        }
    });
}
