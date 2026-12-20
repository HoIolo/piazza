use std::time::Duration;

use cpui::Ui;

use super::{
    Settings,
    section::{Panes, Section},
};
use crate::{
    chat_ui::motion::ease_out,
    skin,
    skin_tokens::{fast_motion_factor, px},
    window_chrome,
};

impl Settings {
    pub(super) fn scroll_pane(&mut self, ui: &mut Ui<'_>) {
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
            ui.scroll().fill().items_center().children(|ui| {
                ui.row()
                    .w_fill()
                    .h(layout.large)
                    .children(window_chrome::drag_spacer);
                ui.column()
                    .w_fill()
                    .max_w(960.0)
                    .px(layout.thread_inset)
                    .pt(layout.large)
                    .pb(px("sp-16"))
                    .gap(px("sp-6"))
                    .children(|ui| {
                        Panes::header(ui, self.section, alpha);
                        if let Some(error) = &self.error {
                            crate::timeline_blocks::error_banner(ui, error);
                        }
                        let progress =
                            ui.animate_from(("settings-section", self.generation), 0.0, 1.0, 1.0);
                        ui.column()
                            .w_fill()
                            .opacity(progress)
                            .offset(0.0, 6.0 * (1.0 - progress))
                            .children(|ui| {
                                if self
                                    .panes
                                    .content(ui, self.section, &self.cwd, &mut self.error)
                                {
                                    let live = matches!(
                                        self.section,
                                        Section::Appearance | Section::Utilities
                                    );
                                    if live || self.section == Section::System {
                                        self.saved_at = Some(now);
                                    }
                                    self.runtime_change |= !live;
                                }
                            });
                    });
            });
        });
    }
}
