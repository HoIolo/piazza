use cpui::Ui;

use crate::workbench::portraits::{self, AgentRole};

#[allow(dead_code)]
pub fn small(ui: &mut Ui<'_>) {
    portraits::circle(ui, AgentRole::Commander, 20.0);
}
