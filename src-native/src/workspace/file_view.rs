use std::path::Path;

use cpui::{IconName, Ui};

use crate::{files::WorkspaceEntry, markdown_syntax, skin};

pub fn directory_rows(
    ui: &mut Ui<'_>,
    entries: &[WorkspaceEntry],
    query: &str,
) -> Option<(String, bool)> {
    let query = query.trim().to_lowercase();
    let entries: Vec<_> = entries
        .iter()
        .filter(|entry| query.is_empty() || entry.name.to_lowercase().contains(&query))
        .collect();
    let mut action = None;
    ui.list(entries.len())
        .row_height(skin::layout().nav_row)
        .fill()
        .show(|ui, index| {
            let entry = entries[index];
            let icon = if entry.directory {
                IconName::Folder
            } else {
                IconName::File
            };
            let mut open = false;
            if ui
                .sidebar_item(&mut open, true, &entry.name)
                .icon(icon)
                .changed()
            {
                action = Some((entry.path.clone(), entry.directory));
            }
        });
    action
}

pub fn text_preview(
    ui: &mut Ui<'_>,
    cwd: &str,
    path: &str,
    text: &str,
    error: &mut Option<String>,
) -> Option<String> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut open_browser = None;
    ui.row().w_fill().gap(layout.tiny).children(|ui| {
        if ui
            .button("复制")
            .icon(IconName::Copy)
            .small()
            .ghost()
            .clicked()
        {
            ui.copy_text(text);
        }
        if is_html(path)
            && ui
                .button("浏览器预览")
                .icon(IconName::Globe)
                .small()
                .ghost()
                .clicked()
        {
            open_browser = Some(Path::new(cwd).join(path).to_string_lossy().into_owned());
        }
        if ui
            .button("系统打开")
            .icon(IconName::ExternalLink)
            .small()
            .ghost()
            .clicked()
        {
            if let Err(err) = open::that(Path::new(cwd).join(path)) {
                *error = Some(err.to_string());
            }
        }
    });
    ui.scroll()
        .fill()
        .p(layout.small)
        .rounded(layout.item_radius)
        .bg(colors.code)
        .children(|ui| markdown_syntax::render_code(ui, text, false, None));
    open_browser
}

pub fn is_html(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
}
