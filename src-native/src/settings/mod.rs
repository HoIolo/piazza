mod account_flow;
mod accounts;
mod accounts_row;
mod accounts_rpc;
mod appearance;
mod appearance_actions;
mod appearance_controls;
mod appearance_grid;
#[cfg(test)]
mod appearance_integration_tests;
mod appearance_sample;
mod appearance_swatches;
pub(crate) mod brand_icons;
mod editors;
mod form_fields;
mod general;
mod list_badges;
mod list_primitives;
mod mcp_add;
mod mcp_form;
mod mcp_pane;
mod mcp_row;
mod memory_dialog;
mod memory_edit;
mod memory_pane;
mod memory_row;
mod metadata;
mod model_controls;
mod model_dialog;
mod model_discovery;
mod model_draft;
pub(crate) mod model_order;
mod model_store;
mod model_sync;
mod models_pane;
mod models_providers;
mod models_row;
mod nav;
mod packages_pane;
mod page;
mod primitives;
mod provider_dialog;
mod provider_header;
mod proxy;
mod proxy_check;
#[cfg(test)]
mod proxy_ui_tests;
mod resources;
mod section;
mod shortcuts_about;
mod skill_edit;
mod skill_row;
#[cfg(test)]
mod switch_tests;
mod system_controls;
mod system_exec;
mod system_pane;
mod thinking;
mod usage_charts;
mod usage_pane;
mod usage_tooltip;
mod utilities;
#[cfg(test)]
pub(crate) mod visual;

use std::time::Duration;

use crate::{chat_ui::motion::ease_out, skin, skin_tokens::px};
use cpui::{Key, Place, Sizing, Ui};
use nav::NavAction;
use section::{Panes, Section};

cpui::actions! {
    pub(crate) enum Navigation {
        Models = "open-model-settings",
        RefreshCatalog = "refresh-model-catalog",
    }
}

#[derive(Default)]
pub struct Settings {
    pub open: bool,
    section: Section,
    generation: usize,
    query: String,
    cwd: String,
    panes: Panes,
    error: Option<String>,
    saved_at: Option<Duration>,
    runtime_change: bool,
    closing: bool,
}

impl Settings {
    pub fn open_models(&mut self) {
        self.open_section(Section::Models);
    }

    pub fn open_default(&mut self) {
        self.open_section(Section::Appearance);
    }
    pub fn open_packages(&mut self) {
        self.open_section(Section::Packages);
    }

    #[cfg(test)]
    pub fn open_system(&mut self) {
        self.open_tab("system");
    }

    #[cfg(test)]
    pub fn open_tab(&mut self, name: &str) {
        self.open_section(Section::from_name(name));
    }

    #[cfg(test)]
    pub fn set_usage_preview(&mut self, report: crate::usage::UsageReport) {
        self.panes.usage.set_preview_report(report);
    }

    fn open_section(&mut self, section: Section) {
        if !self.open {
            self.query.clear();
        }
        self.select(section);
        self.closing = false;
        self.open = true;
    }

    pub fn take_runtime_change(&mut self, ready: bool) -> bool {
        ready && std::mem::take(&mut self.runtime_change)
    }

    pub fn refresh_models(&mut self) {
        self.panes.models.reload();
    }

    pub fn progress(&self, ui: &mut Ui<'_>) -> f32 {
        ui.animate_curve("settings-layer", f32::from(self.open), 1.0, ease_out)
    }

    pub fn layer(
        &mut self,
        ui: &mut Ui<'_>,
        cwd: &str,
        progress: f32,
        updater: &mut crate::updater::Updater,
    ) {
        if progress <= 0.0 {
            if std::mem::take(&mut self.closing) {
                self.panes = Panes::default();
            }
            return;
        }
        let (w, h) = ui.window_size();
        ui.overlay(Place::Exact(0.0, 0.0))
            .size(w, h)
            .opacity(progress)
            .offset(0.0, px("sp-3") * (1.0 - progress))
            .disabled(!self.open)
            .children(|ui| self.ui(ui, cwd, updater));
    }

    fn ui(&mut self, ui: &mut Ui<'_>, cwd: &str, updater: &mut crate::updater::Updater) {
        if self.open && !crate::dialogs::covered(ui) && ui.take_key(Key::Escape) {
            self.close();
        }
        if self.cwd != cwd {
            self.cwd = cwd.into();
            self.select(self.section);
        }
        let colors = skin::palette(ui.theme().is_dark());
        let mut action = None;
        ui.row()
            .fill()
            .when(!colors.glass_active, |row| row.bg(colors.sidebar))
            .children(|ui| {
                action = nav::sidebar(ui, &mut self.query, self.section);
                ui.canvas(1.0, Sizing::FILL).passive().paint(|p| {
                    let (w, h) = p.size();
                    p.rect(cpui::Rect::new(0.0, 0.0, w, h), colors.stage_border);
                });
                ui.column()
                    .fill()
                    .bg(colors.stage_bg)
                    .children(|ui| self.scroll_pane(ui, updater));
            });
        match action {
            Some(NavAction::Back) => self.close(),
            Some(NavAction::Select(s)) if s != self.section => self.select(s),
            _ => {}
        }
    }

    fn close(&mut self) {
        if self.panes.appearance.flush(&mut self.error) {
            self.saved_at = None;
        }
        // Keep the closing frame intact. Resetting earlier starts a second accounts
        // worker during the fade and leaves it running after the settings disappear.
        self.closing = true;
        self.open = false;
    }

    fn select(&mut self, section: Section) {
        self.panes.appearance.flush(&mut self.error);
        (self.section, self.saved_at, self.panes) = (section, None, Panes::default());
        self.generation += 1;
    }
}
