use cpui::{IconName, Ui};

use super::panel_tabs::{Kind, Tab};
use crate::{skin, window_chrome};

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
    extra_reserve: f32,
) -> Option<HeaderAction> {
    let layout = skin::layout();
    let side_chat = tabs
        .iter()
        .any(|tab| Some(tab.id) == selected && tab.kind == Kind::SideChat);
    let reserve = window_chrome::top_right_reserve() + extra_reserve + layout.tiny;
    let width = (ui.available_width() - reserve - 2.0).max(0.0);
    let controls = f32::from(!tabs.is_empty()) + f32::from(side_chat);
    let mut action = None;
    if !tabs.is_empty() {
        action = render_strip(ui, tabs, selected, (width - controls * 28.0).max(0.0));
    }
    if side_chat
        && ui
            .button("再开一个侧边聊天")
            .icon(IconName::MessageCircle)
            .icon_only()
            .small()
            .ghost()
            .clicked()
    {
        action = Some(HeaderAction::AnotherSideChat);
    }
    if !tabs.is_empty() {
        let colors = skin::palette(ui.theme().is_dark());
        let on_new = selected.is_none();
        let clicked = ui
            .row()
            .rounded(layout.tree_radius)
            .when(on_new, |r| r.bg(colors.selected))
            .children(|ui| {
                ui.button("新标签页")
                    .icon(IconName::Plus)
                    .icon_only()
                    .small()
                    .ghost()
                    .clicked()
            });
        if clicked {
            action = Some(HeaderAction::NewTab);
        }
    }
    window_chrome::drag_spacer(ui);
    ui.row().w(reserve).children(|_| {});
    action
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
