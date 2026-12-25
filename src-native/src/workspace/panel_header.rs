use std::f32::consts::{FRAC_PI_2 as Q, PI};

use cpui::{Color, CursorIcon, IconName, Stroke, Ui};

use super::panel_tabs::{Kind, Tab};
use crate::{skin, window_chrome};

const HEADER_BTN_SIZE: f32 = 26.0;

pub enum HeaderAction {
    Select(u64),
    Close(u64, bool),
    NewTab,
    AnotherSideChat,
}

pub fn render(
    ui: &mut Ui<'_>,
    tabs: &[Tab],
    selected: Option<u64>,
    header_w: f32,
    extra_reserve: f32,
) -> Option<HeaderAction> {
    let layout = skin::layout();
    let side_chat = tabs
        .iter()
        .any(|tab| Some(tab.id) == selected && tab.kind == Kind::SideChat);
    // Parent column already applies `pr(surface-gap)`, and the header row adds `gap(tiny)`
    // before the reserve box, so `top_right_reserve() + extra_reserve` aligns right next to
    // the pinned top-right workspace controls without double-counting padding.
    let reserve = window_chrome::top_right_reserve() + extra_reserve;
    let controls = usize::from(!tabs.is_empty()) + usize::from(side_chat);
    let total_children = usize::from(!tabs.is_empty()) + controls + 2;
    let gaps = total_children.saturating_sub(1) as f32 * layout.tiny;
    let strip_w = (header_w - reserve - controls as f32 * HEADER_BTN_SIZE - gaps).max(0.0);
    let mut action = None;
    if !tabs.is_empty() {
        action = render_strip(ui, tabs, selected, strip_w);
    }
    if side_chat
        && header_action_btn(ui, "再开一个侧边聊天", false, draw_side_chat_plus)
    {
        action = Some(HeaderAction::AnotherSideChat);
    }
    if !tabs.is_empty()
        && header_action_btn(ui, "新标签页", selected.is_none(), |ui, fg| {
            ui.icon(IconName::Plus).size(14).text_color(fg).passive();
        })
    {
        action = Some(HeaderAction::NewTab);
    }
    window_chrome::drag_spacer(ui);
    ui.row().w(reserve).children(|_| {});
    action
}

fn header_action_btn(
    ui: &mut Ui<'_>,
    label: &str,
    active: bool,
    glyph: impl FnOnce(&mut Ui<'_>, Color),
) -> bool {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let hovered = ui.local(("panel-hdr-hov", label), || false);
    let fg = if active || hovered {
        colors.primary
    } else {
        colors.secondary
    };
    let (_, resp) = ui
        .row()
        .w(HEADER_BTN_SIZE)
        .h(HEADER_BTN_SIZE)
        .center()
        .rounded(layout.tree_radius)
        .when(active, |r| r.bg(colors.selected))
        .hover(|s| {
            s.bg(if active {
                colors.selected
            } else {
                colors.sidebar_hover
            })
        })
        .as_button(label, None)
        .children_with_response(|ui| glyph(ui, fg));
    ui.local_mut(("panel-hdr-hov", label), || false, |h| *h = resp.hovered());
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

/// Distinct chat-bubble-with-plus glyph (`MessageSquarePlus`) for "open another side chat".
fn draw_side_chat_plus(ui: &mut Ui<'_>, color: Color) {
    ui.canvas(15.0, 15.0).passive().paint(move |p| {
        let shapes = [
            Stroke::Line(4.0, 2.5, 11.0, 2.5),
            Stroke::Arc(11.0, 4.5, 2.0, -Q, 0.0),
            Stroke::Line(13.0, 4.5, 13.0, 9.0),
            Stroke::Arc(11.0, 9.0, 2.0, 0.0, Q),
            Stroke::Line(11.0, 11.0, 5.5, 11.0),
            Stroke::Line(5.5, 11.0, 2.5, 13.2),
            Stroke::Line(2.5, 13.2, 2.5, 9.0),
            Stroke::Line(2.5, 9.0, 2.5, 4.5),
            Stroke::Arc(4.5, 4.5, 2.0, -PI, -Q),
            Stroke::Line(7.75, 4.8, 7.75, 8.8),
            Stroke::Line(5.75, 6.8, 9.75, 6.8),
        ];
        p.strokes(&shapes, 1.25, color);
    });
}

fn render_strip(
    ui: &mut Ui<'_>,
    tabs: &[Tab],
    selected: Option<u64>,
    width: f32,
) -> Option<HeaderAction> {
    let mut action = None;
    let mut selected_rect = None;
    let (_, scroll) = ui
        .scroll()
        .flex_row()
        .max_w(width)
        .gap(skin::layout().tiny)
        .items_center()
        .children_with_response(|ui| {
            for tab in tabs {
                let active = selected == Some(tab.id);
                let (next, rect) = ui.key(tab.id, |ui| {
                    super::panel_tab_button::render_tab(ui, tab, active)
                });
                action = next.or(action.take());
                if active {
                    selected_rect = Some(rect);
                }
            }
        });
    let last = ui.local("workspace-visible-tab", || None::<u64>);
    if selected != last
        && let Some(rect) = selected_rect
        && rect.w > 0.0
        && let Some((offset, _, _)) = ui.scroll_metrics(&scroll)
    {
        let viewport = ui.scroll_rect(&scroll);
        let dx = (rect.right() - viewport.right()).max(0.0) + (rect.x - viewport.x).min(0.0);
        if dx.abs() > 0.5 {
            ui.scroll_to_offset(&scroll, offset + dx);
        }
        ui.local_mut(
            "workspace-visible-tab",
            || None::<u64>,
            |last| *last = selected,
        );
    }
    action
}

pub fn confirm_close(ui: &mut Ui<'_>, closing: &mut Option<u64>) -> Option<u64> {
    let id = (*closing)?;
    let outcome = ui
        .dialog("close-side-chat")
        .title("关闭侧边聊天？")
        .children(|ui| {
            ui.text("这个标签里的对话不会被保留。");
            ui.row()
                .w_fill()
                .justify_end()
                .gap(skin::layout().small)
                .children(|ui| {
                    let cancel = ui.button("取消").outline().clicked();
                    let close = ui.button("关闭").primary().clicked();
                    close.then_some(true).or(cancel.then_some(false))
                })
        })
        .flatten();
    if outcome.is_some() {
        ui.close_dialog("close-side-chat");
    }
    if !ui.is_dialog_open("close-side-chat") {
        *closing = None;
    }
    (outcome == Some(true)).then_some(id)
}
