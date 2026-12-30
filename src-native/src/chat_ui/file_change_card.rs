use cpui::{CursorIcon, Ui};

use super::{
    file_change_collect::FileChange,
    file_change_rows::{FileRowAction, render_file_row, render_header},
    motion,
    state::UiState,
};
use crate::skin;

const VISIBLE_COUNT: usize = 3;

/// Exact React `FileChangeCard`: `已编辑 N 个文件 +X -Y`, `撤销` + `审核`, smooth row reveal.
/// Returns `Some(None)` when clicking `审核` (full workspace review) or `Some(Some(path))`
/// when clicking a specific edited file row.
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    exchange_idx: usize,
    changes: &[FileChange],
) -> Option<Option<String>> {
    if changes.is_empty() {
        return None;
    }
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let expanded = state.expanded_files.contains(&exchange_idx);
    let cwd = state.cwd.clone();
    let head = &changes[..changes.len().min(VISIBLE_COUNT)];
    let tail = &changes[head.len()..];
    let (mut open_review, mut open_preview, mut expand_now): (
        Option<Option<String>>,
        Option<String>,
        bool,
    ) = (None, None, false);
    motion::rise_in(ui, ("fcard", exchange_idx), |ui| {
        ui.column().w_fill().py(layout.small).children(|ui| {
            ui.column()
                .w_fill()
                .rounded(layout.card)
                .border(1, colors.border)
                .bg(colors.surface)
                .children(|ui| {
                    if render_header(ui, changes) {
                        open_review = Some(None);
                    }
                    super::divider(ui, colors.border);
                    ui.scroll().w_fill().max_h(144.0).children(|ui| {
                        for (idx, change) in head.iter().enumerate() {
                            if idx > 0 {
                                super::divider(ui, colors.border_subtle);
                            }
                            match render_file_row(ui, change, &cwd) {
                                Some(FileRowAction::OpenReview) => {
                                    open_review = Some(Some(change.path.clone()));
                                }
                                Some(FileRowAction::OpenPreview) => {
                                    open_preview = Some(change.path.clone());
                                }
                                None => {}
                            }
                        }
                        if !tail.is_empty() {
                            ui.reveal(("fchg", exchange_idx), expanded, |ui| {
                                for change in tail {
                                    super::divider(ui, colors.border_subtle);
                                    match render_file_row(ui, change, &cwd) {
                                        Some(FileRowAction::OpenReview) => {
                                            open_review = Some(Some(change.path.clone()));
                                        }
                                        Some(FileRowAction::OpenPreview) => {
                                            open_preview = Some(change.path.clone());
                                        }
                                        None => {}
                                    }
                                }
                            });
                        }
                    });
                    if !tail.is_empty() && !expanded {
                        super::divider(ui, colors.border_subtle);
                        let (_, more) = ui
                            .row()
                            .w_fill()
                            .h(36.0)
                            .px(layout.gutter)
                            .items_center()
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                ui.text(format!("再显示 {} 个文件", tail.len()))
                                    .text_size(14.0)
                                    .text_color(colors.primary);
                            });
                        if more.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        expand_now = more.clicked();
                    }
                });
        });
    });
    if expand_now {
        state.expanded_files.insert(exchange_idx);
    }
    if let Some(rel) = open_preview {
        state.pending_open_file = Some(rel);
    }
    open_review
}
