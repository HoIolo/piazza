use std::path::Path;

use cpui::{Bitmap, CursorIcon, IconName, Ui};

use crate::{attachments, skin};

pub(super) fn is_image_path(path: &Path) -> bool {
    path.is_file()
        && path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp"
            )
        })
}

pub(super) struct ComposerImage {
    pub file: attachments::Attachment,
    pub thumb: Option<Bitmap>,
}

pub(super) fn render_tray(
    files: &mut Vec<ComposerImage>,
    loading: bool,
    ui: &mut Ui<'_>,
    busy: bool,
) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let mut remove = None;
    ui.flow()
        .w_fill()
        .pt(layout.medium)
        .px(layout.gutter)
        .pb(layout.tiny)
        .gap(layout.small)
        .children(|ui| {
            for (index, item) in files.iter().enumerate() {
                if render_item(ui, item, busy) {
                    remove = Some(index);
                }
            }
            if loading {
                ui.text("正在添加附件…")
                    .text_size(12.0)
                    .text_color(colors.tertiary);
            }
        });
    if let Some(index) = remove {
        files.remove(index);
    }
}

fn render_item(ui: &mut Ui<'_>, item: &ComposerImage, busy: bool) -> bool {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let mut removed = false;
    if let Some(bmp) = &item.thumb {
        let (w, h) = bmp.size();
        let (bw, bh) = (w.max(1) as f32, h.max(1) as f32);
        let scale = (74.0 / bw).max(74.0 / bh);
        ui.stack()
            .size(76.0, 76.0)
            .p(1.0)
            .rounded(layout.card)
            .border(1, colors.border)
            .bg(colors.surface)
            .children(|ui| {
                ui.row()
                    .size(74.0, 74.0)
                    .center()
                    .overflow_hidden()
                    .children(|ui| {
                        ui.image(bmp)
                            .size((bw * scale).round(), (bh * scale).round());
                    });
                ui.row()
                    .w_fill()
                    .h_fill()
                    .justify_end()
                    .items_start()
                    .p(4.0)
                    .children(|ui| {
                        let (_, btn) = ui
                            .row()
                            .size(18.0, 18.0)
                            .center()
                            .rounded(999.0)
                            .bg(colors.surface)
                            .border(1, colors.border)
                            .hover(|s| s.bg(colors.hover))
                            .disabled(busy)
                            .children_with_response(|ui| {
                                ui.icon(IconName::Close)
                                    .size(11)
                                    .text_color(colors.secondary)
                                    .passive();
                            });
                        if btn.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if btn.clicked() {
                            removed = true;
                        }
                    });
            });
    } else {
        ui.row()
            .px(layout.small)
            .py(4.0)
            .gap(layout.tiny)
            .items_center()
            .rounded(layout.item_radius)
            .bg(colors.hover)
            .children(|ui| {
                ui.icon(IconName::Image)
                    .size(13)
                    .text_color(colors.secondary)
                    .passive();
                ui.text(&item.file.name).text_size(12.0);
                if ui
                    .button("移除")
                    .icon(IconName::Close)
                    .icon_only()
                    .small()
                    .ghost()
                    .disabled(busy)
                    .clicked()
                {
                    removed = true;
                }
            });
    }
    removed
}
