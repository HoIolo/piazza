use cpui::{Bitmap, CursorIcon, IconName, Ui};

use crate::{
    attachments,
    image_lightbox::{self, LightboxImage},
    skin,
};

pub(super) struct ComposerImage {
    pub file: attachments::Attachment,
    pub thumb: Option<Bitmap>,
    pub raw_bytes: Vec<u8>,
}

pub(super) fn render_tray(files: &mut Vec<ComposerImage>, loading: bool, ui: &mut Ui<'_>) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (mut remove, mut preview) = (None, None);
    ui.flow()
        .w_fill()
        .pt(layout.medium)
        .px(layout.gutter)
        .pb(layout.tiny)
        .gap(layout.small)
        .children(|ui| {
            for (index, item) in files.iter().enumerate() {
                let (rm, clicked) = render_item(ui, item);
                if rm {
                    remove = Some(index);
                } else if clicked {
                    preview = Some(index);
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
    } else if let Some(clicked_idx) = preview {
        open_gallery(files, clicked_idx);
    }
}

fn open_gallery(files: &[ComposerImage], clicked_idx: usize) {
    let (mut gallery, mut target) = (Vec::new(), 0usize);
    for (idx, item) in files.iter().enumerate() {
        if let Some(bitmap) = &item.thumb {
            if idx == clicked_idx {
                target = gallery.len();
            }
            gallery.push(LightboxImage {
                name: item.file.name.clone(),
                bitmap: bitmap.clone(),
                raw_bytes: item.raw_bytes.clone(),
            });
        }
    }
    image_lightbox::open(gallery, target);
}

fn render_item(ui: &mut Ui<'_>, item: &ComposerImage) -> (bool, bool) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (mut removed, mut clicked) = (false, false);
    if let Some(bmp) = &item.thumb {
        let (w, h) = bmp.size();
        let (bw, bh) = (w.max(1) as f32, h.max(1) as f32);
        let scale = (78.0 / bw).max(78.0 / bh);
        let (_, card) = ui
            .stack()
            .size(80.0, 80.0)
            .p(1.0)
            .rounded(10.0)
            .border(1, colors.border_strong)
            .bg(colors.surface)
            .children_with_response(|ui| {
                ui.row()
                    .size(78.0, 78.0)
                    .center()
                    .rounded(8.0)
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
                            .children_with_response(|ui| {
                                ui.icon(IconName::Close)
                                    .size(11)
                                    .text_color(colors.secondary)
                                    .passive();
                            });
                        if btn.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        removed = btn.clicked();
                    });
            });
        if card.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        clicked = !removed && card.clicked();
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
                removed = ui
                    .button("移除")
                    .icon(IconName::Close)
                    .icon_only()
                    .small()
                    .ghost()
                    .clicked();
            });
    }
    (removed, clicked)
}
