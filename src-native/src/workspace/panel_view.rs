use cpui::Ui;

use super::{
    Panel,
    panel_header::{self, HeaderAction},
    panel_launcher,
    panel_tabs::Kind,
};
use crate::{dialogs, skin};

impl Panel {
    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut Ui<'_>,
        cwd: &str,
        session: Option<&str>,
        trust: &str,
        projects: &[crate::sessions::ProjectGroup],
        covered: bool,
        extra_reserve: f32,
        swarm: &mut crate::swarm::SwarmState,
    ) -> Option<crate::swarm::SwarmUiAction> {
        for tab in &mut self.tabs {
            tab.poll();
        }
        if self.width < 1.0 {
            return None;
        }
        let layout = skin::layout();
        let colors = skin::palette(ui.theme().is_dark());
        let shown = ui.animate_curve(
            "workspace-panel-opacity",
            f32::from(self.open),
            1.0,
            crate::chat_ui::motion::ease,
        );
        let gap = crate::skin_tokens::px("surface-gap").min(self.width);
        ui.column()
            .w(gap)
            .h_fill()
            .pt(layout.titlebar)
            .pb(layout.small)
            .overflow_hidden()
            .disabled(!self.open)
            .opacity(shown)
            .children(|ui| {
                if gap >= 1.0 {
                    self.sizing.handle(ui);
                }
            });
        let right = gap.min((self.width - gap).max(0.0));
        let surface_w = (self.width - gap - right).max(0.0);
        let pad_surface = self
            .tabs
            .iter()
            .find(|t| self.selected == Some(t.id))
            .is_some_and(|t| !matches!(t.kind, Kind::SideChat | Kind::Terminal));
        let mut swarm_action = None;
        ui.column()
            .w((self.width - gap).max(0.0))
            .h_fill()
            .pr(right)
            .pb(layout.small)
            .overflow_hidden()
            .opacity(shown)
            .disabled(!self.open)
            .children(|ui| {
                crate::window_chrome::drag_titlebar(ui, layout.titlebar, |ui| {
                    ui.row()
                        .w_fill()
                        .h_fill()
                        .gap(layout.tiny)
                        .items_center()
                        .children(|ui| self.header(ui, surface_w, extra_reserve));
                });
                ui.column()
                    .fill()
                    .rounded(layout.surface)
                    .bg(colors.stage_bg)
                    .border(
                        1,
                        if colors.glass_active {
                            colors.stage_border
                        } else {
                            colors.border_subtle
                        },
                    )
                    .overflow_hidden()
                    .children(|ui| {
                        ui.column()
                            .fill()
                            .p(if pad_surface { layout.small } else { 0.0 })
                            .children(|ui| {
                                swarm_action = self.body(
                                    ui, cwd, session, trust, projects, surface_w, covered, shown,
                                    swarm,
                                );
                            });
                    });
            });
        if self.closing.is_none() && ui.is_dialog_open("close-side-chat") {
            ui.close_dialog("close-side-chat");
        }
        if let Some(id) = panel_header::confirm_close(ui, &mut self.closing) {
            self.remove(id);
        }
        swarm_action
    }

    fn header(&mut self, ui: &mut Ui<'_>, header_w: f32, extra_reserve: f32) {
        match panel_header::render(ui, &self.tabs, self.selected, header_w, extra_reserve) {
            Some(HeaderAction::Select(id)) => self.selected = Some(id),
            Some(HeaderAction::Close(id, true)) => {
                self.closing = Some(id);
                ui.open_dialog("close-side-chat");
            }
            Some(HeaderAction::Close(id, false)) => self.remove(id),
            Some(HeaderAction::NewTab) => self.selected = None,
            Some(HeaderAction::AnotherSideChat) => {
                self.open_tab(Kind::SideChat);
            }
            None => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn body(
        &mut self,
        ui: &mut Ui<'_>,
        cwd: &str,
        session: Option<&str>,
        trust: &str,
        projects: &[crate::sessions::ProjectGroup],
        surface_w: f32,
        covered: bool,
        shown: f32,
        swarm: &mut crate::swarm::SwarmState,
    ) -> Option<crate::swarm::SwarmUiAction> {
        let mut preview = None;
        let mut swarm_action = None;
        // Keep native child webviews hidden while the panel slides in/out or is covered by a
        // dialog, while letting an already-visible WebView/video resize live during handle drag.
        let covered = covered
            || !self.open
            || !self.sizing.settled()
            || shown < 0.999
            || dialogs::covered(ui);
        for tab in &mut self.tabs {
            if self.selected == Some(tab.id) {
                ui.key(tab.id, |ui| {
                    let (p, a) =
                        tab.ui(ui, cwd, session, trust, projects, surface_w, covered, swarm);
                    preview = p.map(|path| (tab.kind, path));
                    swarm_action = a;
                });
            } else {
                tab.hide();
            }
        }
        if let Some((kind, path)) = preview {
            if kind == Kind::Browser {
                self.select_or_open(Kind::Files).open_file(path);
            } else {
                self.select_or_open(Kind::Browser).navigate(path);
            }
        } else if self.open && self.selected.is_none() {
            if let Some(kind) = panel_launcher::new_tab_launcher(ui) {
                self.select_or_open(kind);
            }
        }
        match swarm_action {
            Some(crate::swarm::SwarmUiAction::OpenFile(rel)) => {
                self.open_file_preview(rel);
                None
            }
            Some(crate::swarm::SwarmUiAction::OpenReview(path)) => {
                self.open_review_file(path);
                None
            }
            Some(crate::swarm::SwarmUiAction::OpenPanel) => {
                self.open_swarm();
                None
            }
            other => other,
        }
    }
}
