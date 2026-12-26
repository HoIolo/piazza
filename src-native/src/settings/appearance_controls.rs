use super::{appearance_actions::footer, appearance_swatches::swatches, primitives};
use crate::sidebar_icons::actions as icons;
use crate::{
    chat_ui::motion::ease,
    skin,
    skin_presets::{self, BackdropMode, Customization},
    skin_tokens::px,
};
use cpui::Ui;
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
            primitives::divider(ui);
            let fallback = config.backdrop != BackdropMode::Solid
                && ui.backdrop() == config.backdrop.to_cpui()
                && !ui.backdrop_active();
            let desc = if fallback {
                "系统未开启透明效果或不支持当前材质，已自动回退为纯色"
            } else {
                "分层透光材质：外框与侧栏通透毛玻璃，主对话区微透护眼"
            };
            let options = if cfg!(target_os = "macos") {
                [("solid", "纯色"), ("mica", "柔和"), ("acrylic", "毛玻璃")]
            } else {
                [("solid", "纯色"), ("mica", "云母"), ("acrylic", "毛玻璃")]
            };
            primitives::row(ui, "窗口背景材质", Some(desc), |ui| {
                if let Some(choice) =
                    primitives::segmented(ui, &options, config.backdrop.as_str())
                    && let Some(mode) = BackdropMode::from_str_opt(choice)
                {
                    config.set_backdrop(mode);
                }
            });
            primitives::divider(ui);
            primitives::row(
                ui,
                "自定义画布与文字色",
                Some("按个人喜好覆写当前主题的底色与主文字色"),
                |ui| {
                    let (label, icon) = if *advanced {
                        ("收起", icons::UP)
                    } else {
                        ("展开", icons::DOWN)
                    };
                    if super::list_primitives::pill_button(ui, Some(icon), label, false) {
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
