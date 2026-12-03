use cpui::{CursorIcon, Place, ResizeEdge, Sizing, Ui};

pub fn resize_edges(ui: &mut Ui<'_>) {
    if cfg!(target_os = "macos") || ui.is_maximized() {
        return;
    }
    let (w, h) = ui.window_size();
    let (e, c) = (5.0, 9.0);
    let strips = [
        (
            0.0,
            0.0,
            c,
            c,
            ResizeEdge::NorthWest,
            CursorIcon::ResizeHorizontal,
        ),
        (
            w - c,
            0.0,
            c,
            c,
            ResizeEdge::NorthEast,
            CursorIcon::ResizeHorizontal,
        ),
        (
            0.0,
            h - c,
            c,
            c,
            ResizeEdge::SouthWest,
            CursorIcon::ResizeHorizontal,
        ),
        (
            w - c,
            h - c,
            c,
            c,
            ResizeEdge::SouthEast,
            CursorIcon::ResizeHorizontal,
        ),
        (
            c,
            0.0,
            (w - 2.0 * c).max(0.0),
            e,
            ResizeEdge::North,
            CursorIcon::ResizeVertical,
        ),
        (
            c,
            h - e,
            (w - 2.0 * c).max(0.0),
            e,
            ResizeEdge::South,
            CursorIcon::ResizeVertical,
        ),
        (
            0.0,
            c,
            e,
            (h - 2.0 * c).max(0.0),
            ResizeEdge::West,
            CursorIcon::ResizeHorizontal,
        ),
        (
            w - e,
            c,
            e,
            (h - 2.0 * c).max(0.0),
            ResizeEdge::East,
            CursorIcon::ResizeHorizontal,
        ),
    ];
    for (x, y, sw, sh, edge, cursor) in strips {
        if sw <= 0.0 || sh <= 0.0 {
            continue;
        }
        let (_, resp) = ui
            .overlay(Place::Exact(x, y))
            .w(sw)
            .h(sh)
            .children_with_response(|ui| {
                ui.canvas(Sizing::FILL, Sizing::FILL).paint(|_| {});
            });
        if resp.hovered() {
            ui.set_cursor(cursor);
            if ui.input().pressed {
                ui.drag_resize_window(edge);
            }
        }
    }
}
