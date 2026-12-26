use cpui::{IconName, Ui};

use crate::{background::Job, git, skin};

#[derive(Default)]
pub struct Review {
    cwd: String,
    focus_path: Option<String>,
    force_refresh: bool,
    pending: Option<Job<(String, Option<(u32, u32)>)>>,
    diff: String,
    stat: Option<(u32, u32)>,
    error: Option<String>,
}

impl Review {
    pub fn open(&mut self, path: Option<String>) {
        self.focus_path = path;
        self.force_refresh = true;
    }

    pub fn view(&mut self, ui: &mut Ui<'_>, cwd: &str) {
        if cwd.is_empty() {
            ui.text("先打开项目目录。").muted();
            return;
        }
        let layout = skin::layout();
        let colors = skin::palette(ui.theme().is_dark());
        let mut refresh = self.cwd != cwd || std::mem::take(&mut self.force_refresh);
        let mut clear_focus = false;
        let header_title = match &self.focus_path {
            Some(p) => p.rsplit('/').next().unwrap_or(p.as_str()).to_owned(),
            None => "工作区变更".to_owned(),
        };
        ui.row()
            .w_fill()
            .h(32.0)
            .px(layout.small)
            .gap(layout.small)
            .items_center()
            .children(|ui| {
                ui.text(&header_title)
                    .text_size(13.0)
                    .font_medium()
                    .truncate();
                if self.focus_path.is_none()
                    && let Some((add, del)) = self.stat
                {
                    ui.text(format!("+{add}"))
                        .mono()
                        .text_size(12.0)
                        .text_color(colors.diff_add);
                    ui.text(format!("-{del}"))
                        .mono()
                        .text_size(12.0)
                        .text_color(colors.diff_del);
                }
                ui.spacer();
                if self.focus_path.is_some()
                    && ui.button("全部改动").small().ghost().clicked()
                {
                    clear_focus = true;
                }
                if ui
                    .button("刷新改动")
                    .icon(IconName::Refresh)
                    .icon_only()
                    .small()
                    .ghost()
                    .clicked()
                {
                    refresh = true;
                }
            });
        if clear_focus {
            self.focus_path = None;
            refresh = true;
        }
        if refresh {
            if self.cwd != cwd {
                self.focus_path = None;
            }
            self.cwd = cwd.into();
            let dir = self.cwd.clone();
            let focus = self.focus_path.clone();
            self.pending = Some(Job::run(ui.waker(), move || {
                let stat = git::diff_stat(&dir);
                git::diff(&dir, focus.as_deref()).map(|diff| (diff, stat))
            }));
            self.diff.clear();
            self.error = None;
        }
        if let Some(result) = self.pending.as_ref().and_then(Job::poll) {
            self.pending = None;
            match result {
                Ok((diff, stat)) => {
                    self.diff = diff;
                    self.stat = stat;
                }
                Err(error) => self.error = Some(error),
            }
        }
        if self.pending.is_some() {
            ui.row().px(layout.small).gap(layout.small).children(|ui| {
                ui.spinner();
                ui.text("正在读取改动…").muted();
            });
            return;
        }
        if let Some(error) = &self.error {
            crate::timeline_blocks::error_banner(ui, error);
            return;
        }
        if self.diff.is_empty() {
            ui.column().fill().center().children(|ui| {
                ui.text("工作区没有未提交的改动").muted();
            });
            return;
        }
        let lines: Vec<_> = self.diff.lines().collect();
        ui.list(lines.len())
            .row_height(21)
            .fill()
            .show(|ui, index| {
                let line = lines[index];
                let (bg, fg) = if line.starts_with('+') && !line.starts_with("+++") {
                    (Some(colors.diff_add.alpha(0.11)), colors.diff_add)
                } else if line.starts_with('-') && !line.starts_with("---") {
                    (Some(colors.diff_del.alpha(0.11)), colors.diff_del)
                } else if line.starts_with("@@") {
                    (Some(colors.blue.alpha(0.08)), colors.blue)
                } else if line.starts_with("diff ") || line.starts_with("index ") {
                    (None, colors.tertiary)
                } else {
                    (None, colors.primary)
                };
                ui.row()
                    .w_fill()
                    .px(layout.small)
                    .when_some(bg, |c, color| c.bg(color))
                    .children(|ui| {
                        ui.text(line)
                            .text_color(fg)
                            .mono()
                            .text_size(12.0)
                            .truncate();
                    });
            });
    }
}
