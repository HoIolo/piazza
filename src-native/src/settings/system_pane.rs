use cpui::Ui;

use super::{
    primitives,
    proxy::ProxyPane,
    system_controls::{computer_use, shell},
    system_exec::execution_and_data_cards,
};
use crate::config;

#[derive(Default)]
pub(super) struct SystemPane {
    proxy: ProxyPane,
    shells: Option<Vec<crate::shells::ShellOption>>,
    error: Option<String>,
}

impl SystemPane {
    pub(super) fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        let mut settings = match config::settings_path().and_then(|path| config::read_json(&path)) {
            Ok(value) if value.is_object() => value,
            other => {
                let error = other
                    .err()
                    .unwrap_or_else(|| "settings.json 须为 JSON 对象。".into());
                crate::timeline_blocks::error_banner(ui, &error);
                return false;
            }
        };
        let mut dirty = self.proxy.ui(ui, &mut settings);
        primitives::card(ui, Some("运行时"), |ui| {
            primitives::row(
                ui,
                "运行时来源",
                Some("Piazza 内置 Pi SDK、Node.js 与 Cua Driver，无需另装"),
                |_| {},
            );
        });
        dirty |= computer_use(ui, &mut settings);
        if cfg!(windows) {
            let shells = self.shells.get_or_insert_with(crate::shells::detect);
            dirty |= shell(ui, shells, &mut settings);
        }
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
}
