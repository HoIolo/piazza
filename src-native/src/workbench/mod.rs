mod agents_view;
mod attention_card;
mod board_view;
pub mod chrome;
mod composer;
mod composer_mentions;
mod hud;
#[allow(dead_code)]
pub mod portraits;
mod service;
mod sources_view;
mod state;
mod task_actions;
mod tasks;
mod view;
#[cfg(test)]
pub mod visual_agent;
mod welcome;

use crate::{
    chat::Chat,
    mention_search::MentionSearch,
    orchestration::model::{ModelRef, TaskAccess},
    sessions::ProjectGroup,
    skin,
};
use cpui::Ui;
use service::{Service, Snapshot};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::mpsc::Receiver,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkbenchTab {
    #[default]
    Attention,
    AllRuns,
    Agents,
    Sources,
}

#[derive(Clone, Debug)]
pub(crate) struct AgentDraft {
    pub creating: bool,
    pub original_scope: String,
    pub id: String,
    pub name: String,
    pub description: String,
    pub scope: String,
    pub access: TaskAccess,
    pub model: Option<ModelRef>,
    pub thinking_level: Option<String>,
    pub avatar: Option<String>,
    pub allow_shell: bool,
    pub allowed_paths_text: String,
    pub max_steps_text: String,
    pub auto_route: bool,
    pub enabled: bool,
    pub system_prompt: String,
}

impl Default for AgentDraft {
    fn default() -> Self {
        Self {
            creating: true,
            original_scope: "global".into(),
            id: String::new(),
            name: String::new(),
            description: String::new(),
            scope: "global".into(),
            access: TaskAccess::ReadOnly,
            model: None,
            thinking_level: None,
            avatar: None,
            allow_shell: true,
            allowed_paths_text: String::new(),
            max_steps_text: "28".into(),
            auto_route: true,
            enabled: true,
            system_prompt: String::new(),
        }
    }
}

pub struct Workbench {
    pub open: bool,
    pub tab: WorkbenchTab,
    pub show_hud: bool,
    service: Option<Service>,
    incoming: Option<Receiver<Result<Snapshot, String>>>,
    incoming_is_refresh: bool,
    pending_actions: VecDeque<service::Action>,
    pub(crate) snapshot: Snapshot,
    cwd: String,
    pub(crate) selected: String,
    pub(crate) selected_run: Option<i64>,
    pub(crate) selected_attention: Option<i64>,
    pub(crate) selected_agent: Option<String>,
    pub(crate) agent_draft: Option<AgentDraft>,
    draft: String,
    pub(crate) mention_search: MentionSearch,
    pub(crate) mention_dismissed: Option<String>,
    pub(crate) mention_selected: usize,
    pending_prompt: Option<String>,
    target: Option<i64>,
    pub(crate) answer_drafts: HashMap<i64, String>,
    pub(crate) expanded_tasks: HashSet<i64>,
    pub(crate) collapsed_tasks: HashSet<i64>,
    pub(crate) source_repo: String,
    pub(crate) source_authors: String,
    pub(crate) source_token: String,
    pub(crate) source_prompt: String,
    pub(crate) chat_ui: crate::chat_ui::UiState,
    notice: Option<String>,
    error: Option<String>,
    #[cfg(test)]
    offline: bool,
}

impl Default for Workbench {
    fn default() -> Self {
        Self {
            open: false,
            tab: WorkbenchTab::Attention,
            show_hud: false,
            service: None,
            incoming: None,
            incoming_is_refresh: false,
            pending_actions: VecDeque::new(),
            snapshot: Snapshot::default(),
            cwd: String::new(),
            selected: String::new(),
            selected_run: None,
            selected_attention: None,
            selected_agent: None,
            agent_draft: None,
            draft: String::new(),
            mention_search: MentionSearch::default(),
            mention_dismissed: None,
            mention_selected: 0,
            pending_prompt: None,
            target: None,
            answer_drafts: HashMap::new(),
            expanded_tasks: HashSet::new(),
            collapsed_tasks: HashSet::new(),
            source_repo: String::new(),
            source_authors: String::new(),
            source_token: String::new(),
            source_prompt: String::new(),
            chat_ui: crate::chat_ui::UiState::default(),
            notice: None,
            error: None,
            #[cfg(test)]
            offline: false,
        }
    }
}

impl Workbench {
    pub fn attention_count(&self) -> usize {
        self.snapshot.attention.len()
    }

    pub fn active_count(&self) -> usize {
        self.snapshot.active.len()
    }

    pub fn running_count(&self) -> usize {
        self.snapshot
            .active
            .iter()
            .filter(|t| {
                matches!(
                    t.status,
                    crate::orchestration::model::TaskStatus::Running
                        | crate::orchestration::model::TaskStatus::Verifying
                )
            })
            .count()
    }

    pub(super) fn is_user_busy(&self) -> bool {
        self.incoming.is_some() && !self.incoming_is_refresh
    }

    pub fn open_tab(&mut self, tab: WorkbenchTab) {
        self.open = true;
        self.tab = tab;
    }

    pub fn agent_ui(
        &mut self,
        ui: &mut Ui<'_>,
        cwd: &mut String,
        projects: &[ProjectGroup],
        chat: &mut Chat,
        avail: f32,
    ) {
        if !self.prepare(ui, cwd) {
            return;
        }
        let (action, open_tab) = view::agent_chat(self, ui, cwd, projects, chat, avail);
        if let Some(action) = action {
            self.request(ui, action);
        }
        if let Some(tab) = open_tab {
            self.open_tab(tab);
        }
        self.patch_dialog(ui);
    }

    pub fn workbench_ui(
        &mut self,
        ui: &mut Ui<'_>,
        cwd: &mut String,
        projects: &[ProjectGroup],
        chat: &mut Chat,
        avail: f32,
    ) {
        if !self.prepare(ui, cwd) {
            return;
        }
        if let Some(action) = board_view::workbench_board(self, ui, cwd, projects, chat, avail) {
            self.request(ui, action);
        }
        self.patch_dialog(ui);
    }

    pub fn active_title(&self) -> Option<&str> {
        self.snapshot
            .chats
            .iter()
            .find(|c| c.id == self.selected)
            .map(|c| c.title.as_str())
    }

    fn prepare(&mut self, ui: &mut Ui<'_>, cwd: &str) -> bool {
        if cwd.is_empty() {
            ui.column().fill().center().children(|ui| {
                ui.text("请先打开一个项目目录。").muted();
            });
            return false;
        }
        #[cfg(test)]
        if self.offline {
            if self.cwd.is_empty() {
                self.cwd = cwd.into();
            }
            return true;
        }
        if self.cwd != cwd {
            self.cwd = cwd.into();
            if self.service.is_some() {
                self.request(ui, service::Action::Refresh);
            }
        }
        self.sync(ui);
        true
    }

    fn patch_dialog(&self, ui: &mut Ui<'_>) {
        if let Some(patch) = &self.snapshot.patch {
            let dark = ui.theme().is_dark();
            let colors = skin::palette(dark);
            ui.dialog("task-patch").title("隔离副本补丁审阅").children(|ui| {
                ui.scroll().w_fill().h(380).gap(1.0).children(|ui| {
                    for line in patch.lines() {
                        let (bg, fg) = if line.starts_with("+++")
                            || line.starts_with("---")
                            || line.starts_with("diff ")
                        {
                            (colors.agent_panel, colors.primary)
                        } else if line.starts_with("@@") {
                            (colors.agent_tint, colors.agent_accent)
                        } else if line.starts_with('+') {
                            (
                                colors.diff_add.alpha(if dark { 0.16 } else { 0.11 }),
                                colors.diff_add,
                            )
                        } else if line.starts_with('-') {
                            (
                                colors.diff_del.alpha(if dark { 0.16 } else { 0.11 }),
                                colors.diff_del,
                            )
                        } else {
                            (colors.canvas.alpha(0.0), colors.secondary)
                        };
                        ui.row().w_fill().px(8.0).py(1.0).bg(bg).children(|ui| {
                            ui.text(line)
                                .mono()
                                .text_size(12.0)
                                .text_color(fg)
                                .w_fill()
                                .selectable();
                        });
                    }
                });
            });
        }
    }

    pub(crate) fn choose(&mut self, chat: String) {
        self.selected = chat;
        self.incoming = None;
        self.incoming_is_refresh = false;
        self.pending_actions
            .retain(|action| !matches!(action, service::Action::Refresh));
        self.snapshot.turns.clear();
        self.snapshot.live.clear();
        self.snapshot.patch = None;
        self.chat_ui.stream_reveal.clear();
        self.target = None;
        self.draft.clear();
        self.pending_prompt = None;
        self.error = None;
        self.notice = None;
        if let Some(service) = &self.service {
            service.mark_dirty();
        }
    }

    pub(crate) fn choose_chat(&mut self, chat_id: String, workspace: String) {
        self.open = false;
        if !workspace.is_empty() {
            self.cwd = workspace;
        }
        self.choose(chat_id);
    }
}
