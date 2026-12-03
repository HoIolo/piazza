use cpui::Ui;
use serde_json::{Value, json};

use super::{
    general::read_settings,
    primitives,
    system_controls::{computer_use, shell},
    system_exec::execution_and_data_cards,
};
use crate::{config, skin};

#[derive(Default)]
pub(super) struct SystemPane {
    proxy_draft: Option<String>,
    custom_proxy: bool,
    shells: Option<Vec<crate::shells::ShellOption>>,
    error: Option<String>,
}

impl SystemPane {
    pub(super) fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        let mut settings = read_settings();
        primitives::card(ui, Some("运行时"), |ui| {
            primitives::row(
                ui,
                "运行时来源",
                Some("Piazza 内置 Pi SDK、Node.js 与 Open Computer Use，无需另装"),
                |_| {},
            );
        });
        let mut dirty = computer_use(ui, &mut settings);
        if cfg!(windows) {
            let shells = self.shells.get_or_insert_with(crate::shells::detect);
            dirty |= shell(ui, shells, &mut settings);
        }
        dirty |= self.proxy(ui, &mut settings);
        dirty |= execution_and_data_cards(ui, &mut settings);
        let saved = dirty
            && match config::settings_path().and_then(|path| config::write_json(&path, &settings)) {
                Ok(()) => {
                    self.error = None;
                    true
                }
                Err(error) => {
                    self.error = Some(error);
                    false
                }
            };
        if let Some(error) = &self.error {
            crate::timeline_blocks::error_banner(ui, error);
        }
        saved
    }

    fn proxy(&mut self, ui: &mut Ui<'_>, settings: &mut Value) -> bool {
        let saved = settings["httpProxy"]
            .as_str()
            .or_else(|| settings["proxy"].as_str())
            .unwrap_or("")
            .to_owned();
        let current = if self.custom_proxy || !saved.is_empty() {
            "custom"
        } else {
            "system"
        };
        let mut mode = current;
        let mut applied = false;
        primitives::card(ui, Some("网络代理"), |ui| {
            primitives::row(
                ui,
                "代理模式",
                Some("自定义代理将同时应用于 HTTP_PROXY 与 HTTPS_PROXY"),
                |ui| {
                    if let Some(pick) = primitives::segmented(
                        ui,
                        &[("system", "跟随系统"), ("custom", "自定义")],
                        current,
                    ) {
                        self.custom_proxy = pick == "custom";
                        self.proxy_draft = None;
                        mode = pick;
                        if pick == "system" && !saved.is_empty() {
                            settings["httpProxy"] = json!("");
                            applied = true;
                        }
                    }
                },
            );
            ui.reveal_height(
                "settings-proxy-address",
                mode == "custom",
                crate::chat_ui::motion::ease,
                |ui| {
                    primitives::divider(ui);
                    let layout = skin::layout();
                    ui.column()
                        .w_fill()
                        .p(layout.gutter)
                        .gap(layout.medium)
                        .children(|ui| {
                            ui.text("代理地址").font_medium();
                            ui.row()
                                .w_fill()
                                .gap(layout.small)
                                .items_center()
                                .children(|ui| {
                                    let draft =
                                        self.proxy_draft.get_or_insert_with(|| saved.clone());
                                    let submit = ui
                                        .text_input(draft)
                                        .w_fill()
                                        .placeholder("http://127.0.0.1:7890")
                                        .submitted();
                                    let changed = draft.trim() != saved;
                                    let click = ui
                                        .button("应用")
                                        .outline()
                                        .small()
                                        .disabled(!changed)
                                        .clicked();
                                    if changed && (submit || click) {
                                        settings["httpProxy"] = json!(draft.trim());
                                        self.custom_proxy = !draft.trim().is_empty();
                                        self.proxy_draft = None;
                                        applied = true;
                                    }
                                });
                        });
                },
            );
        });
        applied
    }
}
