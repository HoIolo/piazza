mod canvas;
#[cfg(test)]
mod tests;

use std::{path::Path, time::Instant};

use cpui::{Align, Place, Ui};

use crate::{
    chat::Chat, chat_ui::motion::ease_out, projects::Projects, skin, skin_tokens::motion_factor,
    window_chrome,
};

const BRAILLE: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const PHASES: [&str; 3] = [
    "正在启动 Agent 运行时…",
    "正在加载模型与工具集…",
    "正在同步工作区上下文…",
];

#[derive(Default)]
pub struct BootSplash {
    started_at: Option<Instant>,
    ever_shown: bool,
    settled: bool,
}

impl BootSplash {
    pub fn active(&mut self, scan: bool, empty: bool, connecting: bool, ready: bool) -> bool {
        if self.settled {
            return false;
        }
        if ready || (empty && !connecting && !scan) {
            self.settled = true;
            return false;
        }
        self.ever_shown = true;
        self.started_at.get_or_insert_with(Instant::now);
        true
    }

    pub fn render_app(&mut self, ui: &mut Ui<'_>, projects: &Projects, chat: &Chat, cwd: &str) {
        let ready =
            !projects.groups.is_empty() || chat.connected || chat.sleeping || chat.error.is_some();
        self.render(ui, projects.loading(), projects.settled_empty(), chat.connecting(), ready, cwd);
    }

    pub fn render(&mut self, ui: &mut Ui<'_>, scan: bool, empty: bool, conn: bool, ready: bool, cwd: &str) {
        let active = self.active(scan, empty, conn, ready);
        if !self.ever_shown {
            return;
        }
        let alpha = ui.animate_curve("boot-splash-open", f32::from(active), motion_factor("dur-slow"), ease_out);
        if alpha <= 0.01 && !active {
            return;
        }
        let t = if ui.theme().motion <= 0.0 {
            0.35
        } else {
            ui.request_repaint();
            self.started_at.map_or(0.0, |s| s.elapsed().as_secs_f32())
        };
        let dark = ui.theme().is_dark();
        let (palette, syntax, layout) = (skin::palette(dark), skin::syntax(dark), skin::layout());
        let (win_w, win_h) = ui.window_size();
        let status = if scan && !conn {
            "正在扫描工作区与历史会话…"
        } else {
            PHASES[((t / 1.35) as usize).min(PHASES.len() - 1)]
        };
        let spinner = BRAILLE[((t * 11.0) as usize) % BRAILLE.len()];
        let project = Path::new(cwd).file_name().and_then(|n| n.to_str()).filter(|s| !s.is_empty());

        ui.overlay(Place::Exact(0.0, 0.0)).size(win_w, win_h).opacity(alpha).disabled(!active).children(|ui| {
            ui.canvas(win_w, win_h).passive().paint(move |p| canvas::paint_backdrop(p, t, palette, dark));
        });
        ui.overlay(Place::Exact(0.0, 0.0)).size(win_w, win_h).opacity(alpha).disabled(!active).children(|ui| {
            ui.row().w(win_w).h(layout.titlebar).pr(window_chrome::controls_width()).children(window_chrome::drag_spacer);
            ui.column().fill().center().pb(layout.titlebar).offset(0.0, -10.0 * (1.0 - alpha)).gap(layout.gutter).children(|ui| {
                ui.canvas(112.0, 112.0).passive().paint(move |p| canvas::paint_emblem(p, t, palette, syntax, dark));
                render_labels(ui, spinner, status, project, palette);
                ui.row().pt(4.0).children(|ui| {
                    ui.canvas(188.0, 3.0).passive().paint(move |p| canvas::paint_progress(p, t, palette));
                });
            });
        });
    }
}

fn render_labels(ui: &mut Ui<'_>, spinner: &str, status: &str, project: Option<&str>, palette: skin::Palette) {
    ui.column().items_center().gap(skin::layout().small).children(|ui| {
        ui.text("Piazza").text_size(19.0).font_semibold().text_color(palette.primary).text_align(Align::Center);
        ui.row().gap(6.0).items_center().children(|ui| {
            ui.text(spinner).mono().text_size(13.0).text_color(palette.blue);
            ui.text(status).mono().text_size(12.5).text_color(palette.secondary);
        });
        if let Some(name) = project {
            ui.row().px(10.0).py(3.0).rounded(999.0).bg(palette.surface).border(1, palette.border_subtle).children(|ui| {
                ui.text(name).mono().text_size(11.5).text_color(palette.tertiary);
            });
        }
    });
}
