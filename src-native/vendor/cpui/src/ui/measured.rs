use super::Ui;
use crate::{element::Content, style::Style};
use cpui_render::Rect;
use std::hash::Hash;

impl<'a> Ui<'a> {
    /// Measure a variable-height row once, then reserve its height outside the window.
    /// Use a stable key scope per row. Change revision when layout inputs change.
    /// Kept rows (editing, streaming, or animating) always build their children.
    pub fn measured_row<R>(
        &mut self,
        revision: impl Hash,
        keep: bool,
        f: impl FnOnce(&mut Ui<'a>) -> R,
    ) -> (Option<R>, Rect) {
        let id = self.parent.with("measured-row");
        let stamp = id.with((revision, self.theme().font_size.to_bits()));
        let full = self.ctx.full_rect_of(id).unwrap_or_default();
        let height = self.window_size().1;
        let margin = height * 0.2;
        let far = full.bottom() < -margin || full.y > height + margin;
        let now = self.elapsed();
        let grace = self.theme().motion * 2.0;
        let (skip, resume) = self.local_mut(
            id,
            || (stamp, false, now),
            |(version, hidden, changed)| {
                let dirty = *version != stamp;
                if dirty || keep {
                    *version = stamp;
                    *changed = now;
                }
                let stable = now.saturating_sub(*changed).as_secs_f32() >= grace;
                let skip = !dirty && !keep && stable && far && full.h > 0.0;
                let resume = std::mem::replace(hidden, skip);
                (skip, resume)
            },
        );
        let style = Style::column().w_fill();
        let node = self.open(if skip { style.h(full.h) } else { style }, Content::Box);
        let result = if skip {
            // The culling guard forces another layout before paint on large jumps.
            self.ctx.culled.push((id, node, 0.0, 0.0));
            None
        } else {
            self.ctx.passive_rects.push((id, node));
            let old = self.resuming_row;
            self.resuming_row |= resume;
            let result = self.nested(id, f);
            self.resuming_row = old;
            Some(result)
        };
        self.ctx.tree.close();
        (result, full)
    }
}
