use cpui::{CursorIcon, IconName, Ui};

use super::{state::UiState, types::ToolExec};
use crate::{skin, skin_tokens::fast_motion_factor};

pub fn render(ui: &mut Ui<'_>, state: &mut UiState, exec: &ToolExec, args: &str, hovered: bool) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let key = format!("tool-copy:{}", exec.id);
    let copied = state.is_copied(&key);
    let shown = hovered || copied || state.is_hovered(&key);
    let alpha = ui.animate_slower(
        ("tool-copy", &exec.id),
        f32::from(shown),
        fast_motion_factor(),
    );
    if copied {
        ui.request_repaint();
    }
    let label = if copied {
        "已复制工具输出"
    } else {
        "复制工具输出"
    };
    let icon = if copied {
        IconName::Check
    } else {
        IconName::Copy
    };
    let (_, copy) = ui
        .row()
        .size(22.0, 22.0)
        .center()
        .rounded(layout.item_radius)
        .as_button(label, None)
        .hover(|style| style.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(icon)
                .size(12)
                .text_color(colors.tertiary.alpha(alpha))
                .passive();
        });
    if copy.focus_ring() > 0.0 {
        state.next_hovered.insert(key.clone());
    }
    if copy.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if copy.clicked() {
        ui.copy_text(if exec.output.is_empty() {
            args
        } else {
            &exec.output
        });
        state.mark_copied(key);
    }
}
