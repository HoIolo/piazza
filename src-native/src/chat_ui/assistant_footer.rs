use cpui::{CursorIcon, IconName, Ui};

use super::{
    exchange_tools::effective_segments, format::format_timestamp, state::UiState, types::Message,
};
use crate::skin;

fn plain_text(msg: &Message) -> String {
    let segs = effective_segments(msg);
    let joined: String = segs
        .iter()
        .filter(|s| s.kind == "text")
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    if joined.is_empty() {
        msg.text.clone()
    } else {
        joined
    }
}

/// Exact React `AssistantMessage` footer: Copy (`1.6s` Check), GitBranch (`从此分支`), hover timestamp.
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    msg: &Message,
    msg_key: &str,
    forkable: bool,
    time_opacity: f32,
) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let copy_key = format!("acopy:{msg_key}");
    let copied = state.is_copied(&copy_key);
    let mut forked = false;
    ui.row()
        .w_fill()
        .gap(2.0)
        .offset(-4.0, 0.0)
        .items_center()
        .children(|ui| {
            let icon = if copied {
                IconName::Check
            } else {
                IconName::Copy
            };
            if footer_btn(ui, icon, true) {
                ui.copy_text(plain_text(msg));
                state.mark_copied(copy_key);
            }
            if footer_btn(ui, IconName::GitBranch, forkable) {
                forked = true;
            }
            if let Some(ts) = msg.timestamp.filter(|&t| t > 0)
                && time_opacity > 0.02
            {
                ui.row().pl(6.0).opacity(time_opacity).children(|ui| {
                    ui.text(format_timestamp(ts))
                        .text_size(12.0)
                        .text_color(colors.tertiary);
                });
            }
        });
    forked
}

fn footer_btn(ui: &mut Ui<'_>, icon: IconName, enabled: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .size(26.0, 26.0)
        .center()
        .rounded(6.0)
        .when(enabled, |c| c.hover(|s| s.bg(colors.hover)))
        .children_with_response(|ui| {
            let fg = if enabled {
                colors.tertiary
            } else {
                colors.tertiary.alpha(0.4)
            };
            ui.icon(icon).size(14).text_color(fg).passive();
        });
    if enabled && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    enabled && resp.clicked()
}
