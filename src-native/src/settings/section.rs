use crate::sidebar_icons::actions as icons;
use cpui::Ui;

use super::{
    appearance, editors, mcp_pane, memory_pane, metadata, models_pane, packages_pane, resources,
    shortcuts_about, system_pane, usage_pane, utilities,
};
use crate::skin;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) enum Section {
    #[default]
    Appearance,
    Shortcuts,
    Utilities,
    Models,
    Usage,
    Instructions,
    Memory,
    Skills,
    Mcp,
    Packages,
    System,
    About,
}

#[cfg(test)]
impl Section {
    pub(super) fn from_name(name: &str) -> Self {
        match name {
            "utilities" => Self::Utilities,
            "models" => Self::Models,
            "usage" => Self::Usage,
            "memory" => Self::Memory,
            "skills" => Self::Skills,
            "mcp" => Self::Mcp,
            "system" => Self::System,
            _ => Self::Appearance,
        }
    }
}

#[derive(Default)]
pub(super) struct Panes {
    pub appearance: appearance::AppearancePane,
    utilities: utilities::UtilitiesPane,
    instructions: editors::InstructionsPane,
    pub models: models_pane::ModelsPane,
    pub(super) usage: usage_pane::UsagePane,
    resources: resources::Resources,
    memory: memory_pane::MemoryPane,
    mcp: mcp_pane::McpPane,
    packages: packages_pane::PackagesPane,
    system: system_pane::SystemPane,
}

impl Panes {
    pub(super) fn header(&mut self, ui: &mut Ui<'_>, section: Section, saved: f32) {
        let colors = skin::palette(ui.theme().is_dark());
        let layout = skin::layout();
        let item = metadata::section_item(section);
        ui.row()
            .w_fill()
            .gap(layout.gutter)
            .items_start()
            .children(|ui| {
                ui.column().fill().gap(layout.tiny).children(|ui| {
                    ui.text(item.label)
                        .text_size(crate::skin_tokens::px("fs-settings-page"))
                        .font_medium();
                    ui.text(item.subtitle)
                        .when(section == Section::Models, |t| t.w_fill().truncate())
                        .text_size(crate::skin_tokens::px("fs-desc"))
                        .text_color(colors.secondary);
                });
                if saved > 0.0 {
                    ui.row().pt(6.0).opacity(saved).children(|ui| {
                        ui.row()
                            .px(10.0)
                            .py(layout.tiny)
                            .gap(6.0)
                            .items_center()
                            .rounded(crate::skin_tokens::px("r-pill"))
                            .bg(colors.hover)
                            .children(|ui| {
                                icons::CHECK.show(ui, colors.secondary);
                                ui.text(if section == Section::Models {
                                    "已保存"
                                } else {
                                    "已自动保存"
                                })
                                .text_size(crate::skin_tokens::px("fs-code"))
                                .text_color(colors.secondary)
                                .no_shrink();
                            });
                    });
                }
                if section == Section::Models {
                    self.models.catalog_header(ui);
                }
            });
    }

    pub(super) fn content(
        &mut self,
        ui: &mut Ui<'_>,
        section: Section,
        cwd: &str,
        error: &mut Option<String>,
        updater: &mut crate::updater::Updater,
    ) -> bool {
        match section {
            Section::Appearance => self.appearance.ui(ui, error),
            Section::Utilities => self.utilities.ui(ui),
            Section::Shortcuts => {
                shortcuts_about::shortcuts(ui);
                false
            }
            Section::Models => self.models.ui(ui),
            Section::Usage => {
                self.usage.ui(ui);
                false
            }
            Section::Instructions => self.instructions.ui(ui),
            Section::Memory => self.memory.ui(ui, cwd),
            Section::Skills => self.resources.skills(ui, cwd),
            Section::Mcp => self.mcp.servers_ui(ui),
            Section::Packages => self.packages.ui(ui),
            Section::System => self.system.ui(ui),
            Section::About => {
                shortcuts_about::about(ui, updater);
                false
            }
        }
    }
}
