use std::time::Duration;

use cpui::Ui;

use super::{Settings, metadata, primitives, section::Section};
use crate::{
    chat_ui::motion::ease_out,
    skin,
    skin_tokens::{fast_motion_factor, px},
    window_chrome,
};

impl Settings {
    pub(super) fn scroll_pane(&mut self, ui: &mut Ui<'_>, updater: &mut crate::updater::Updater) {
        let layout = skin::layout();
        let now = ui.elapsed();
        let saved = self
            .saved_at
            .is_some_and(|at| now.saturating_sub(at) < Duration::from_millis(1800));
        if saved {
            ui.request_repaint();
        }
        let alpha = ui.animate_curve(
            "settings-save-status",
            f32::from(saved),
            fast_motion_factor(),
            ease_out,
        );
        ui.key(self.section, |ui| {
            // The scroll clip starts below the actual window caption. No list
            // item, scrollbar or hover target can run under a window button.
            let compact = ui.local("compact-heading", || false);
            titlebar(ui, self.section, compact);
            let (_, scroll) = ui
                .scroll()
                .fill()
                .items_center()
                .children_with_response(|ui| {
                    ui.column()
                        .w_fill()
                        .max_w(px("settings-content-w"))
                        .px(layout.thread_inset)
                        .pt(layout.tiny)
                        .pb(px("sp-16"))
                        .gap(px("sp-6"))
                        .children(|ui| {
                            self.panes.header(ui, self.section, alpha);
                            if let Some(error) = &self.error {
                                crate::timeline_blocks::error_banner(ui, error);
                            }
                            let progress = ui.animate_from(
                                ("settings-section", self.generation),
                                0.0,
                                1.0,
                                1.0,
                            );
                            ui.column()
                                .w_fill()
                                .opacity(progress)
                                .offset(0.0, 6.0 * (1.0 - progress))
                                .children(|ui| {
                                    if self.panes.content(
                                        ui,
                                        self.section,
                                        &self.cwd,
                                        &mut self.error,
                                        updater,
                                    ) {
                                        let live = matches!(
                                            self.section,
                                            Section::Appearance | Section::Utilities
                                        );
                                        if live
                                            || matches!(
                                                self.section,
                                                Section::System | Section::Models
                                            )
                                        {
                                            self.saved_at = Some(now);
                                        }
                                        self.runtime_change |= !live;
                                    }
                                });
                        });
                });
            let past_title = ui
                .scroll_metrics(&scroll)
                .is_some_and(|(offset, _, _)| offset >= layout.titlebar);
            if past_title != compact {
                ui.local_mut("compact-heading", || false, |visible| *visible = past_title);
                ui.request_repaint();
            }
        });
    }
}

fn titlebar(ui: &mut Ui<'_>, section: Section, compact: bool) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let alpha = ui.animate_curve(
        "settings-caption",
        f32::from(compact),
        fast_motion_factor(),
        ease_out,
    );
    window_chrome::drag_titlebar(ui, layout.titlebar, |ui| {
        if alpha > 0.0 {
            ui.row()
                .fill()
                .items_center()
                .justify_center()
                .opacity(alpha)
                .children(|ui| {
                    ui.row()
                        .w_fill()
                        .max_w(px("settings-content-w"))
                        .pl(layout.thread_inset)
                        .children(|ui| {
                            ui.text(metadata::section_item(section).label)
                                .text_size(px("fs-body"))
                                .font_medium()
                                .text_color(colors.primary);
                        });
                });
        }
        ui.row()
            .fill()
            .justify_end()
            .children(window_chrome::controls);
    });
    ui.column()
        .w_fill()
        .opacity(alpha)
        .children(primitives::divider);
}
