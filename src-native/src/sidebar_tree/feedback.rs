use std::time::Duration;

use cpui::{CursorIcon, Place, Rect, Response, Ui};

use crate::{sidebar_icons as icons, skin};

#[derive(Default)]
pub(super) struct Feedback {
    title: String,
    folder: bool,
    row: Rect,
    grab_y: f32,
    line: Option<Rect>,
    last: Option<Duration>,
}

impl Feedback {
    pub(super) fn new(title: &str, row: Rect, y: f32, folder: bool) -> Self {
        Self {
            title: title.to_owned(),
            folder,
            row,
            grab_y: y - row.y,
            ..Self::default()
        }
    }

    pub(super) fn draw(
        &mut self,
        ui: &mut Ui<'_>,
        scroll: &Response,
        show: bool,
        line: Option<Rect>,
    ) {
        let alpha = ui.animate("sidebar-drag", f32::from(show));
        if show {
            ui.set_cursor(CursorIcon::Grabbing);
            self.line = line;
            if let Some((x, y)) = ui.input().pointer {
                let view = ui.scroll_rect(scroll);
                // Keep pointer movement unsmoothed, even while the tree scrolls underneath.
                self.row.y = (y - self.grab_y)
                    .clamp(view.y, view.y + (view.h - self.row.h).max(0.0))
                    .round();
                if view.contains(x, y) {
                    self.auto_scroll(ui, scroll, view, y);
                }
            }
        }
        if alpha <= 0.0 || self.row.w <= 0.0 {
            return;
        }
        let layout = skin::layout();
        let colors = skin::palette(ui.theme().is_dark());
        ui.passive_overlay(Place::Exact(self.row.x, self.row.y))
            .size(self.row.w, self.row.h)
            .rounded(layout.row_radius)
            .bg(colors.popover_bg)
            .border(1, colors.popover_border)
            .shadow_md()
            .opacity(alpha)
            .children(|ui| {
                ui.row()
                    .fill()
                    .px(layout.small)
                    .gap(layout.small)
                    .children(|ui| {
                        if self.folder {
                            icons::FOLDER.show(ui, colors.sidebar_text);
                        }
                        ui.text(&self.title)
                            .text_size(14.0)
                            .text_color(colors.sidebar_text)
                            .truncate()
                            .w_fill();
                    });
            });
        if let Some(line) = self.line {
            let view = ui.scroll_rect(scroll);
            let y = line.y.clamp(view.y, view.y + view.h) - line.h / 2.0;
            ui.passive_overlay(Place::Exact(line.x, y))
                .size(line.w, line.h)
                .rounded(line.h / 2.0)
                .bg(colors.blue)
                .opacity(alpha);
        }
    }

    fn auto_scroll(&mut self, ui: &mut Ui<'_>, scroll: &Response, view: Rect, y: f32) {
        let now = ui.elapsed();
        let dt = now
            .saturating_sub(self.last.replace(now).unwrap_or(now))
            .as_secs_f32();
        let Some((offset, viewport, extent)) = ui.scroll_metrics(scroll) else {
            return;
        };
        let edge = 36.0;
        let speed = (y - view.y - view.h + edge).max(0.0) - (view.y + edge - y).max(0.0);
        let max = (extent - viewport).max(0.0);
        if (speed < 0.0 && offset > 0.0) || (speed > 0.0 && offset < max) {
            let next = (offset + speed * 16.0 * dt.min(0.05)).clamp(0.0, max);
            if next != offset {
                ui.scroll_to_offset(scroll, next);
            }
            ui.request_repaint();
        }
    }
}
