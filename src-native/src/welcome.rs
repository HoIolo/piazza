use std::{path::Path, sync::OnceLock};

use cpui::{Bitmap, CursorIcon, IconName, Rect, Sizing, Ui};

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
            if let Some(image) = mascot(theme.is_dark()) {
                ui.image(image).size(mascot_size, mascot_size);
            }
            hero_title(ui, project.as_deref(), palette.primary);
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

fn hero_title(ui: &mut Ui<'_>, project: Option<&str>, color: cpui::Color) {
    let Some(name) = project else {
        ui.title("想让 Piazza 做什么？")
            .font_normal()
            .text_align(cpui::Align::Center);
        return;
    };
    ui.row()
        .justify_center()
        .items_center()
        .gap(6.0)
        .pb(skin::layout().small)
        .children(|ui| {
            ui.title("要在").font_normal();
            ui.column().gap(1.0).children(|ui| {
                ui.title(name).font_normal().truncate();
                ui.canvas(Sizing::FILL, 1.5).paint(|p| {
                    p.rect(Rect::new(0.0, 0.0, p.size().0, 1.2), color);
                });
            });
            ui.title("内开发什么？").font_normal();
        });
}

fn mascot(dark: bool) -> Option<&'static Bitmap> {
    static LIGHT: OnceLock<Option<Bitmap>> = OnceLock::new();
    static DARK: OnceLock<Option<Bitmap>> = OnceLock::new();
    let (slot, bytes) = if dark {
        (
            &DARK,
            include_bytes!("../assets/welcome-dark.png").as_slice(),
        )
    } else {
        (
            &LIGHT,
            include_bytes!("../assets/welcome-light.png").as_slice(),
        )
    };
    slot.get_or_init(|| Bitmap::from_png(bytes).ok()).as_ref()
}
