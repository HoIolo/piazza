use cpui::{App, Place, Shortcut, Ui};

use crate::{
    background::Job, chat::Chat, external::ExternalApp, git::GitBranch, model_form::ModelForm,
    projects::Projects, sidebar, view, window_chrome,
};

#[derive(Default)]
pub struct Piazza {
    pub(crate) projects: Projects,
    pub(crate) chat: Chat,
    pub(crate) bg_chats: crate::chat_pool::BackgroundPool,
    pub(crate) cwd: String,
    pub(crate) selected: Option<String>,
    pub(crate) title: String,
    pub(crate) renaming: bool,
    pub(crate) rename_draft: String,
    pub(crate) model_form: ModelForm,
    pub(crate) search: String,
    pub(crate) project_trust: String,
    pub(crate) agent_mode: bool,
    pub(crate) panel: crate::workspace::Panel,
    pub(crate) bottom_terminal: crate::bottom_terminal::BottomTerminal,
    pub(crate) terminal_open: bool,
    pub(crate) terminal_height: f32,
    pub(crate) terminal_dragging: bool,
    pub(crate) sidebar: crate::sidebar_state::SidebarState,
    pub(crate) workbench: crate::workbench::Workbench,
    pub(crate) settings: crate::settings::Settings,
    pub(crate) external_apps: Vec<ExternalApp>,
    pub(crate) preferred_app: usize,
    pub(crate) git_branch: Option<String>,
    pub(crate) branch_job: Option<Job<Option<String>>>,
    pub(crate) branches: Vec<GitBranch>,
    pub(crate) branches_cwd: String,
    pub(crate) diff_stat: Option<(u32, u32)>,
    pub(crate) diff_stat_cwd: String,
    pub(crate) ctx_bar: crate::context_bar::ContextBarState,
    pub(crate) cu: crate::computer_use::ComputerUse,
    pub(crate) boot: crate::boot_splash::BootSplash,
    pub(crate) idle_mem: crate::mem_trim::IdleMemory,
    pub(crate) updater: crate::updater::Updater,
}

impl App for Piazza {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let waker = ui.waker();
        self.poll_background(ui, &waker);
        if self.settings.take_runtime_change(!self.chat.has_pending_work()) {
            self.project_trust = crate::config::project_trust_level().unwrap_or_default();
            self.reconnect(&waker);
        }
        self.render_scene(ui);
        crate::window_resize::resize_edges(ui);
    }

    fn idle_tick(&mut self, minimized: bool, focused: bool) -> Option<std::time::Duration> {
        self.run_idle_tick(minimized, focused)
    }
}

impl Piazza {
    fn sync_backdrop(&self, ui: &mut Ui<'_>) {
        if crate::skin::set_backdrop_active(ui.backdrop_active()) {
            let font_size = ui.theme().font_size;
            ui.set_themes(
                crate::skin::theme_with_scale(false, font_size),
                crate::skin::theme_with_scale(true, font_size),
            );
        }
        let target = crate::skin::target_stage_alpha(ui.theme().is_dark());
        let animated = ui.animate_curve(
            "backdrop-stage-alpha",
            target,
            2.0,
            crate::skin_motion::ease,
        );
        crate::skin::set_stage_alpha_override(Some(animated));
    }

    pub(crate) fn render_scene(&mut self, ui: &mut Ui<'_>) {
        self.sync_backdrop(ui);
        if ui.action(crate::settings::Navigation::RefreshCatalog) && self.chat.connected {
            self.chat.refresh_models();
        }
        if ui.action(crate::settings::Navigation::Models) && !self.settings.open {
            self.settings.open_models();
        }
        if !self.settings.open
            && !crate::dialogs::covered(ui)
            && !self.agent_mode
            && !self.workbench.open
        {
            if ui.shortcut_pressed(Shortcut::command('p')) {
                self.panel.open_files();
            }
            if ui.shortcut_pressed(Shortcut::new('g').ctrl().shift()) {
                self.panel.open_review();
            }
        }
        let right_allowed = !self.agent_mode && !self.workbench.open;
        if right_allowed && self.chat.swarm.take_open_panel() {
            self.panel.open_swarm();
        }
        self.sidebar
            .update_width(ui, self.panel.open && right_allowed);
        let settings = self.settings.progress(ui);
        let covered = settings > 0.0 || self.settings.open;
        if covered || !right_allowed {
            self.panel.hide_browsers();
        }
        self.panel
            .update_width(ui, self.sidebar.width, right_allowed);
        let mut swarm_action = None;
        if settings < 1.0 {
            ui.row()
                .fill()
                .opacity(1.0 - settings)
                .disabled(self.settings.open)
                .children(|ui| {
                    sidebar::ui(self, ui);
                    view::workspace(self, ui);
                    if right_allowed {
                        let extra = crate::topbar::workspace_controls::extra_width(self);
                        swarm_action = self.panel.ui(
                            ui,
                            &self.cwd,
                            self.chat.session_file.as_deref(),
                            &self.project_trust,
                            &self.projects.groups,
                            covered,
                            extra,
                            &mut self.chat.swarm,
                        );
                    }
                });
        }
        if let Some(act) = swarm_action {
            if let Some(crate::swarm::SwarmUiAction::PrefillMention(worker)) =
                self.chat.apply_swarm_action(act)
            {
                self.chat.draft = format!("@{worker} ");
                self.chat.focus_draft_end = true;
            }
        }
        self.settings.layer(ui, &self.cwd, settings, &mut self.updater);
        crate::dialogs::ui(self, ui);
        if !self.settings.open {
            self.cu.overlay(ui);
        }
        let cw = window_chrome::controls_width();
        let right_tools = !self.settings.open && !self.agent_mode && !self.workbench.open;
        if right_tools {
            let tw = crate::topbar::workspace_controls::width(self);
            let gap = crate::skin::layout().small;
            let x = (ui.window_size().0 - cw - gap - tw).max(0.0);
            ui.overlay(Place::Exact(x, 0.0))
                .children(|ui| crate::topbar::workspace_controls::render(self, ui));
        }
        crate::image_lightbox::render(ui);
        self.updater.render_modal(ui);
        self.boot.render_app(ui, &self.projects, &self.chat, &self.cwd);
        if settings <= 0.0 {
            window_chrome::overlay_controls(ui);
        }
    }
}

pub(crate) fn launch() -> Result<(), cpui::Error> {
    let mut cu = crate::computer_use::ComputerUse::default();
    let projects = crate::startup::Startup::begin(&mut cu);
    let settings = crate::config::settings_path()
        .and_then(|path| crate::config::read_json(&path))
        .unwrap_or_default();
    let customization = crate::skin_presets::Customization::from_value(&settings["appearance"]);
    crate::skin::set_customization(&customization);
    let appearance = match settings["theme"].as_str() {
        Some("dark") => cpui::Appearance::Dark,
        Some("light") => cpui::Appearance::Light,
        _ => cpui::Appearance::System,
    };
    let font_size = crate::skin_theme::font_size(settings["fontSize"].as_str().unwrap_or_default());
    let mut options = cpui::Options::new("Piazza")
        .size(1200, 820)
        .min_size(900, 600)
        .decorations(false)
        .themes(
            crate::skin::theme_with_scale(false, font_size),
            crate::skin::theme_with_scale(true, font_size),
        )
        .appearance(appearance)
        .backdrop(customization.backdrop.to_cpui())
        .locale(cpui::Locale::zh_cn());
    if let Ok(icon) = cpui::Bitmap::from_png(include_bytes!("../icons/128x128@2x.png"))
    {
        options = options.icon(icon);
    }
    cpui::run(options, Piazza { projects, cu, ..Piazza::new() })
}
