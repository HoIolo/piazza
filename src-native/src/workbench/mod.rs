mod board_view;
mod composer;
mod service;
mod state;
mod task_actions;
mod tasks;
mod view;

use crate::protocol::Model;
use cpui::Ui;
use service::{Service, Snapshot};
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub struct Workbench {
    pub open: bool,
    service: Option<Service>,
    incoming: Option<Receiver<Result<Snapshot, String>>>,
    pub(crate) snapshot: Snapshot,
    cwd: String,
    pub(crate) selected: String,
    pub(crate) selected_run: Option<i64>,
    draft: String,
    pending_prompt: Option<String>,
    target: Option<i64>,
    error: Option<String>,
}

impl Workbench {
    pub fn agent_ui(&mut self, ui: &mut Ui<'_>, cwd: &str, model: Option<&Model>, width: f32) {
        if !self.prepare(ui, cwd) {
            return;
        }
        if let Some(action) = view::agent_chat(self, ui, model, width) {
            self.request(ui, action);
        }
        self.patch_dialog(ui);
    }

    pub fn workbench_ui(&mut self, ui: &mut Ui<'_>, cwd: &str, model: Option<&Model>) {
        if !self.prepare(ui, cwd) {
            return;
        }
        if let Some(action) = board_view::workbench_board(self, ui, model) {
            self.request(ui, action);
        }
        self.patch_dialog(ui);
    }

    fn prepare(&mut self, ui: &mut Ui<'_>, cwd: &str) -> bool {
        if cwd.is_empty() {
            ui.column().fill().center().children(|ui| {
                ui.text("请先打开一个项目目录。").muted();
            });
            return false;
        }
        if self.cwd != cwd {
            self.cwd = cwd.into();
            self.choose(String::new());
        }
        self.sync(ui);
        true
    }

    fn patch_dialog(&self, ui: &mut Ui<'_>) {
        if let Some(patch) = &self.snapshot.patch {
            ui.dialog("task-patch").title("任务补丁").children(|ui| {
                ui.scroll().w_fill().h(340).children(|ui| {
                    ui.text(patch).mono().text_size(12.0).w_fill().selectable();
                });
            });
        }
    }

    pub(crate) fn choose(&mut self, chat: String) {
        self.selected = chat;
        self.incoming = None;
        self.snapshot.turns.clear();
        self.snapshot.runs.clear();
        self.snapshot.live.clear();
        self.snapshot.patch = None;
        self.selected_run = None;
        self.target = None;
        self.draft.clear();
        self.pending_prompt = None;
        self.error = None;
    }
}
