use super::Editor;
use crate::context::Context;

#[derive(Clone, Copy, Debug)]
pub(super) struct AutoGrow {
    pub max_height: f32,
    pub ease: fn(f32) -> f32,
}

impl AutoGrow {
    /// Return viewport height, vertical offset and whether wheel input is needed.
    pub fn layout(
        self,
        ctx: &mut Context,
        editor: &Editor<'_, '_>,
        minimum: f32,
        line: f32,
        caret_y: f32,
        edited: bool,
    ) -> (f32, f32, bool) {
        let id = editor.id;
        let advance = editor.layout.advance;
        let extent = line + editor.lines.len().saturating_sub(1) as f32 * advance;
        let limit = line + ((self.max_height - line) / advance).floor() * advance;
        let target = extent.min(limit).max(minimum);
        let height = ctx.animate_length_with(id, 2, target, 1.0, self.ease);
        if extent <= height {
            ctx.cancel_wheel(id);
            return (height, 0.0, false);
        }

        // Keep manual scrolling until the next edit, caret move or reflow.
        let state = ctx.scroll.entry(id).or_default();
        let follow = edited || state.extent != extent || state.viewport != height;
        let mut offset = state.offset;
        if follow {
            offset = offset.min(caret_y).max(caret_y + line - height);
        }
        state.offset = offset.clamp(0.0, extent - height);
        state.viewport = height;
        state.extent = extent;
        let offset = state.offset;
        if follow {
            ctx.cancel_wheel(id);
        }
        (height, offset, true)
    }
}
