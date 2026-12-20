use cpui::Ui;
use serde_json::{Value, json};

use super::{general, primitives};

const KEY: &str = "rsiEnabled";
const TITLE: &str = "积累编码经验（RSI）";
const DESCRIPTION: &str =
    "需启用内置记忆。影子模式仅在本机记录定位、修改和验证经验，不会将经验注入日常对话。";
const PAUSED: &str = "内置记忆已关闭，RSI 暂停记录。请先在「记忆」中启用内置记忆。";

#[derive(Default)]
pub(super) struct UtilitiesPane {
    state: Option<Preference>,
    error: Option<String>,
}

struct Preference {
    enabled: bool,
    memory: bool,
}

impl Preference {
    fn from(settings: &Value) -> Self {
        Self {
            enabled: settings[KEY].as_bool() == Some(true),
            memory: settings["memory"]["enabled"].as_bool() != Some(false),
        }
    }

    fn switch(&self, ui: &mut Ui<'_>) -> bool {
        let mut next = self.enabled;
        let description = if self.memory { DESCRIPTION } else { PAUSED };
        primitives::card(ui, Some("编码辅助"), |ui| {
            primitives::row(ui, TITLE, Some(description), |ui| {
                // A paused preference can still be turned off.
                ui.switch(&mut next, "")
                    .aria_label(TITLE)
                    .disabled(!self.memory && !self.enabled);
            });
        });
        next != self.enabled
    }
}

#[cfg(test)]
#[path = "utilities_integration.rs"]
mod integration;

impl UtilitiesPane {
    pub(super) fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        let state = self
            .state
            .get_or_insert_with(|| Preference::from(&general::read_settings()));
        if state.switch(ui) {
            match general::set_setting(KEY, json!(!state.enabled)) {
                Ok(()) => {
                    state.enabled = !state.enabled;
                    self.error = None;
                    return true;
                }
                Err(message) => self.error = Some(message),
            }
        }
        if let Some(error) = &self.error {
            crate::timeline_blocks::error_banner(ui, error);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rsi_requires_explicit_opt_in_and_respects_disabled_memory() {
        for settings in [
            json!({}),
            json!({"rsiEnabled": "true"}),
            json!({"rsiEnabled": false}),
        ] {
            let state = Preference::from(&settings);
            assert!(!state.enabled);
            assert!(state.memory);
        }
        let state = Preference::from(&json!({"rsiEnabled": true, "memory": {"enabled": false}}));
        assert!(state.enabled);
        assert!(!state.memory);
    }
}
