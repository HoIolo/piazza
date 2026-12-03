use super::{appearance_actions::footer, appearance_swatches::swatches, primitives};
use crate::{
    chat_ui::motion::ease,
    skin,
    skin_presets::{self, Customization},
    skin_tokens::px,
};
use cpui::{IconName, Ui};
use std::time::Instant;

#[derive(Default)]
pub struct Controls {
    advanced: Option<bool>,
    notice: Option<(&'static str, Instant)>,
}

impl Controls {
    pub fn ui(&mut self, ui: &mut Ui<'_>, config: &mut Customization) {
        let layout = skin::layout();
        let preset = skin_presets::find(&config.preset).palette(ui.theme().is_dark());
        let advanced = self
            .advanced
            .get_or_insert(config.custom_surface.is_some() || config.custom_ink.is_some());
        primitives::card(ui, Some("个性化微调"), |ui| {
            primitives::row(
                ui,
                "强调色",
                Some("用于开关、选中态、链接与发送按钮，可随主题或自由取色"),
                |ui| swatches(ui, &mut config.accent, &preset.accent),
            );
            primitives::divider(ui);
            primitives::row(
                ui,
                "界面对比度",
                Some("调节分割线与次要文字的清晰度，50 为标准"),
                |ui| {
                    ui.row().gap(layout.small).items_center().children(|ui| {
                        let blue = skin::palette(ui.theme().is_dark()).blue;
                        ui.slider(&mut config.contrast, 25..=85)
                            .step(5)
                            .w(132.0)
                            .accent(blue);
                        ui.text(format!("{}%", config.contrast))
                            .text_size(px("fs-desc"))
                            .muted()
                            .no_shrink();
                    });
                },
            );
            #[cfg(target_os = "macos")]
            {
                primitives::divider(ui);
                primitives::toggle_row(
                    ui,
                    "侧栏使用纯色背景",
                    "关闭系统毛玻璃透底，让所选主题的侧栏配色更纯粹",
                    &mut config.opaque_sidebar,
                );
            }
            primitives::divider(ui);
            primitives::row(
                ui,
                "自定义画布与文字色",
                Some("按个人喜好覆写当前主题的底色与主文字色"),
                |ui| {
                    if ui
                        .button(if *advanced { "收起" } else { "展开" })
                        .icon(if *advanced {
                            IconName::ChevronUp
                        } else {
                            IconName::ChevronDown
                        })
                        .outline()
                        .small()
                        .clicked()
                    {
                        *advanced = !*advanced;
                    }
                },
            );
            ui.reveal_height("theme-custom-colors", *advanced, ease, |ui| {
                primitives::divider(ui);
                color_row(
                    ui,
                    "画布底色",
                    "主对话区与卡片背景基色",
                    &mut config.custom_surface,
                    &preset.surface,
                );
                primitives::divider(ui);
                color_row(
                    ui,
                    "主文字色",
                    "对话正文与标题前景色，次要文字与边框会自动派生",
                    &mut config.custom_ink,
                    &preset.ink,
                );
            });
            primitives::divider(ui);
            footer(ui, config, &mut self.notice);
        });
    }
}

fn color_row(
    ui: &mut Ui<'_>,
    title: &str,
    description: &str,
    value: &mut Option<String>,
    fallback: &str,
) {
    primitives::row(ui, title, Some(description), |ui| {
        let mut color = skin_presets::color(value.as_deref().unwrap_or(fallback));
        ui.row()
            .gap(skin::layout().small)
            .items_center()
            .children(|ui| {
                if ui.color_picker(&mut color).changed() {
                    *value = Some(skin_presets::hex(color));
                }
                if value.is_some() && ui.button("还原").ghost().small().clicked() {
                    *value = None;
                }
            });
    });
}
