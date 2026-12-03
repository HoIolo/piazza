use std::{
    path::Path,
    time::{Duration, Instant},
};

use cpui::{IconName, Ui};

use super::primitives;
use crate::{agent_resources, form_controls, skin, skin_tokens::px};

#[derive(Default)]
pub(super) struct InstructionsPane {
    path: String,
    saved: Option<String>,
    draft: String,
    saved_at: Option<Instant>,
    error: Option<String>,
}

impl InstructionsPane {
    pub(super) fn ui(&mut self, ui: &mut Ui<'_>) -> bool {
        if self.saved.is_none() && self.error.is_none() {
            self.load();
        }
        if let Some(error) = &self.error {
            crate::timeline_blocks::error_banner(ui, error);
        }
        let mut save = false;
        primitives::card(ui, Some("全局 AGENTS.md"), |ui| {
            save = self.toolbar(ui);
            primitives::divider(ui);
            let layout = skin::layout();
            ui.column().w_fill().pt(layout.medium).px(layout.gutter).pb(layout.gutter)
                .children(|ui| {
                    form_controls::textarea(ui, &mut self.draft)
                        .rows(19)
                        .placeholder("在此编写全局系统规范，例如：回复语言偏好、代码风格约定、提交规范等。Piazza 会在每个项目启动会话时自动加载。")
                        .show();
                });
        });
        save && self.save()
    }

    fn toolbar(&self, ui: &mut Ui<'_>) -> bool {
        let layout = skin::layout();
        let mut save = false;
        let dirty = self
            .saved
            .as_ref()
            .is_some_and(|saved| saved != &self.draft);
        let show_saved = self
            .saved_at
            .is_some_and(|at| at.elapsed() < Duration::from_millis(1800));
        let path = if self.path.is_empty() {
            "AGENTS.md"
        } else {
            &self.path
        };
        ui.row()
            .w_fill()
            .px(layout.gutter)
            .py(layout.medium)
            .items_center()
            .gap(layout.medium)
            .children(|ui| {
                ui.text(path)
                    .mono()
                    .text_size(px("fs-code"))
                    .muted()
                    .truncate();
                ui.spacer();
                if show_saved {
                    let color = skin::palette(ui.theme().is_dark()).diff_add;
                    ui.icon(IconName::Check)
                        .size(13)
                        .text_color(color)
                        .passive();
                    ui.text("已保存").text_sm().text_color(color).no_shrink();
                    ui.request_repaint();
                }
                if let Some(parent) = Path::new(&self.path)
                    .parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                {
                    let label = if cfg!(target_os = "macos") {
                        "在访达中打开"
                    } else {
                        "打开所在文件夹"
                    };
                    if ui
                        .button(label)
                        .icon(IconName::FolderOpen)
                        .outline()
                        .small()
                        .clicked()
                    {
                        let _ = crate::external::open_with("", &parent.to_string_lossy());
                    }
                }
                save = ui
                    .button("保存指令")
                    .primary()
                    .small()
                    .disabled(!dirty)
                    .clicked();
            });
        save
    }

    fn save(&mut self) -> bool {
        match agent_resources::write_global_instructions(&self.draft) {
            Ok(document) => {
                self.path = document.path;
                self.saved = Some(document.content);
                self.saved_at = Some(Instant::now());
                self.error = None;
                true
            }
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    fn load(&mut self) {
        match agent_resources::read_global_instructions() {
            Ok(document) => {
                self.path = document.path;
                self.draft.clone_from(&document.content);
                self.saved = Some(document.content);
            }
            Err(error) => self.error = Some(error),
        }
    }
}
