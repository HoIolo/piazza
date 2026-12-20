use cpui::{Align, CursorIcon, IconName, Side, Ui};

use super::{Workbench, chrome, composer_mentions, service::Action};
use crate::{
    chat::Chat,
    composer_picker,
    orchestration::domain::{AutonomyLevel, WorkspacePolicy},
    sessions::ProjectGroup,
    sidebar_menu_ui::check_row,
    skin,
};

const AUTONOMY_TIERS: [(AutonomyLevel, &str, &str); 3] = [
    (
        AutonomyLevel::Manual,
        "手动审批",
        "只读自动跑，改代码前逐项确认",
    ),
    (
        AutonomyLevel::Balanced,
        "平衡自治",
        "隔离副本并行改，落地前确认",
    ),
    (
        AutonomyLevel::TrustedLocal,
        "本地自检",
        "允许自动跑本地测试与事件监听",
    ),
];

pub(super) fn composer_box(
    state: &mut Workbench,
    ui: &mut Ui<'_>,
    cwd: &mut String,
    projects: &[ProjectGroup],
    chat: &mut Chat,
    busy: bool,
    placeholder: &str,
) -> Option<Action> {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let model = chat.model.clone();
    let mut action = None;
    let can_send =
        !busy && state.service.is_some() && model.is_some() && !state.draft.trim().is_empty();
    let target_title = state.target.and_then(|tid| {
        state.snapshot.runs.iter().find_map(|r| {
            r.tasks
                .iter()
                .find(|t| t.id == tid)
                .map(|t| (tid, t.input.title.clone()))
        })
    });
    let ws = chrome::workspace_name(&state.cwd);
    let policy = state
        .snapshot
        .policy
        .clone()
        .unwrap_or_else(|| WorkspacePolicy::default_for(state.cwd.clone()));

    let rim = cpui::Color::hex(if dark { 0xffffff } else { 0x000000 })
        .alpha(if dark { 0.14 } else { 0.06 });

    ui.column().w_fill().pb(layout.gutter).children(|ui| {
        let (_, box_resp) = ui
            .column()
            .w_fill()
            .pt(12.0)
            .px(16.0)
            .pb(10.0)
            .gap(8.0)
            .rounded(layout.input)
            .border(1, rim)
            .hover(|s| s.border(1, colors.border_strong))
            .bg(colors.input)
            .when(!dark, |c| c.shadow_md())
            .children_with_response(|ui| {
                // Targeted Task Follow-up Pill (minimal, no avatar noise)
                if let Some((tid, title)) = target_title {
                    ui.row()
                        .w_fill()
                        .px(9.0)
                        .py(5.0)
                        .gap(7.0)
                        .items_center()
                        .rounded(8.0)
                        .bg(colors.agent_tint)
                        .children(|ui| {
                            chrome::status_dot(ui, colors.agent_accent, false);
                            ui.text(format!("补充给工单 #{tid} · {title}"))
                                .text_size(12.0)
                                .font_medium()
                                .text_color(colors.agent_accent)
                                .truncate()
                                .w_fill();
                            let (_, clear) = ui
                                .row()
                                .w(20.0)
                                .h(20.0)
                                .center()
                                .rounded(6.0)
                                .hover(|s| s.bg(colors.agent_accent.alpha(0.14)))
                                .children_with_response(|ui| {
                                    ui.icon(IconName::Close)
                                        .size(12)
                                        .text_color(colors.agent_accent)
                                        .passive();
                                });
                            if clear.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if clear.clicked() {
                                state.target = None;
                            }
                        });
                } else if let Some(tid) = state.target {
                    ui.row()
                        .px(9.0)
                        .py(4.0)
                        .gap(6.0)
                        .items_center()
                        .rounded(8.0)
                        .bg(colors.agent_tint)
                        .children(|ui| {
                            ui.text(format!("补充给工单 #{tid}"))
                                .text_size(12.0)
                                .font_medium()
                                .text_color(colors.agent_accent);
                            if ui.button("清除").ghost().small().clicked() {
                                state.target = None;
                            }
                        });
                }

                // Multi-line Goal Input
                let max_height = crate::composer::editor_limit(ui);
                let submitted = ui
                    .textarea(&mut state.draft)
                    .auto_grow(2, max_height, crate::skin_motion::ease)
                    .bare()
                    .submit_on_enter(true)
                    .placeholder(placeholder)
                    .w_fill()
                    .submitted();
                if submitted {
                    if !composer_mentions::accept_selected_on_enter(state) && can_send {
                        if let Some(m) = &model {
                            action = Some(state.send(m, &chat.thinking_level));
                        }
                    }
                }

                // Bottom Toolbar: @ Mention Button + Project Picker + Model Picker + Autonomy Picker + Send
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(6.0)
                    .children(|ui| {
                        // 0. Quick `@` Mention Trigger
                        let (_, at_btn) = ui
                            .row()
                            .h(26.0)
                            .px(7.0)
                            .center()
                            .rounded(7.0)
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                ui.text("@")
                                    .text_size(13.0)
                                    .font_medium()
                                    .text_color(colors.secondary)
                                    .no_shrink();
                            });
                        if !busy && at_btn.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if !busy && at_btn.clicked() {
                            state.mention_dismissed = None;
                            if !state.draft.ends_with('@') {
                                if !state.draft.is_empty()
                                    && !state.draft.ends_with(char::is_whitespace)
                                {
                                    state.draft.push(' ');
                                }
                                state.draft.push('@');
                            }
                        }

                        // 1. Project Picker
                        let (_, proj_trigger) = ui
                            .row()
                            .h(26.0)
                            .px(8.0)
                            .gap(5.0)
                            .items_center()
                            .rounded(7.0)
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                ui.icon(IconName::Folder)
                                    .size(13)
                                    .text_color(colors.secondary)
                                    .passive();
                                ui.text(&ws)
                                    .text_size(12.5)
                                    .text_color(colors.primary)
                                    .truncate();
                                if !projects.is_empty() {
                                    ui.icon(IconName::ChevronDown)
                                        .size(11)
                                        .text_color(colors.tertiary)
                                        .passive();
                                }
                            });
                        if !projects.is_empty() && proj_trigger.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if !projects.is_empty() {
                            let mut picked_ws: Option<String> = None;
                            ui.popover(&proj_trigger)
                                .side(Side::Top)
                                .align(Align::Start)
                                .w(240.0)
                                .menu_panel(
                                    colors.popover_bg,
                                    colors.popover_border,
                                    layout.palette_radius,
                                    colors.popover_shadow,
                                )
                                .children(|ui| {
                                    ui.scroll().w_fill().max_h(220.0).children(|ui| {
                                        for group in projects {
                                            if check_row(
                                                ui,
                                                IconName::Folder,
                                                &group.name,
                                                None,
                                                group.cwd == *cwd,
                                            )
                                            .clicked()
                                            {
                                                picked_ws = Some(group.cwd.clone());
                                                ui.close_popover();
                                            }
                                        }
                                    });
                                });
                            if let Some(next_ws) = picked_ws {
                                *cwd = next_ws.clone();
                                state.cwd = next_ws;
                                state.selected.clear();
                                action = Some(Action::Refresh);
                            }
                        }

                        // 2. Model Picker
                        composer_picker::model_picker(chat, ui, busy, 196.0);

                        // 3. Interactive Autonomy Mode Picker (single place on chat stage!)
                        let (_, mode_trigger) = ui
                            .row()
                            .h(26.0)
                            .px(8.0)
                            .gap(4.0)
                            .items_center()
                            .rounded(7.0)
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                ui.text(policy.autonomy.label())
                                    .text_size(12.0)
                                    .text_color(colors.secondary)
                                    .no_shrink();
                                ui.icon(IconName::ChevronDown)
                                    .size(11)
                                    .text_color(colors.tertiary)
                                    .passive();
                            });
                        if !busy && mode_trigger.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if !busy {
                            let mut picked_tier: Option<AutonomyLevel> = None;
                            ui.popover(&mode_trigger)
                                .side(Side::Top)
                                .align(Align::Start)
                                .w(256.0)
                                .menu_panel(
                                    colors.popover_bg,
                                    colors.popover_border,
                                    layout.palette_radius,
                                    colors.popover_shadow,
                                )
                                .children(|ui| {
                                    ui.column().w_fill().p(4.0).gap(2.0).children(|ui| {
                                        for (tier, title, desc) in AUTONOMY_TIERS {
                                            let selected = policy.autonomy == tier;
                                            let (_, row) = ui
                                                .row()
                                                .w_fill()
                                                .px(9.0)
                                                .py(7.0)
                                                .gap(8.0)
                                                .items_start()
                                                .rounded(7.0)
                                                .when(selected, |c| c.bg(colors.agent_tint))
                                                .hover(|s| s.bg(colors.hover))
                                                .children_with_response(|ui| {
                                                    ui.column().fill().gap(1.5).children(|ui| {
                                                        ui.text(title)
                                                            .text_size(12.5)
                                                            .font_medium()
                                                            .text_color(if selected {
                                                                colors.agent_accent
                                                            } else {
                                                                colors.primary
                                                            });
                                                        ui.text(desc)
                                                            .text_size(11.0)
                                                            .text_color(colors.secondary)
                                                            .w_fill();
                                                    });
                                                    if selected {
                                                        ui.column().pt(2.0).children(|ui| {
                                                            ui.icon(IconName::Check)
                                                                .size(13)
                                                                .text_color(colors.agent_accent)
                                                                .passive();
                                                        });
                                                    }
                                                });
                                            if row.hovered() {
                                                ui.set_cursor(CursorIcon::Pointer);
                                            }
                                            if row.clicked() {
                                                if !selected {
                                                    picked_tier = Some(tier);
                                                }
                                                ui.close_popover();
                                            }
                                        }
                                    });
                                });
                            if let Some(next_tier) = picked_tier {
                                action = Some(Action::SetPolicy(WorkspacePolicy {
                                    autonomy: next_tier,
                                    ..policy.clone()
                                }));
                            }
                        }

                        ui.spacer();

                        // 4. Send CTA (matches Dev Chat's calm dark/light send button)
                        let send_bg = if can_send {
                            colors.send_btn
                        } else {
                            colors.send_btn_disabled
                        };
                        let send_fg = colors.text_on_dark;
                        let (_, send_btn) = ui
                            .row()
                            .h(28.0)
                            .px(12.0)
                            .gap(5.0)
                            .items_center()
                            .rounded(14.0)
                            .bg(send_bg)
                            .when(can_send, |c| {
                                c.hover(|s| s.bg(colors.send_btn.mix(send_fg, 0.12)))
                            })
                            .disabled(!can_send)
                            .children_with_response(|ui| {
                                ui.text("发送")
                                    .text_size(12.5)
                                    .font_medium()
                                    .text_color(send_fg)
                                    .no_shrink();
                                ui.icon(IconName::ArrowUp)
                                    .size(13)
                                    .text_color(send_fg)
                                    .passive();
                            });
                        if can_send && send_btn.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if can_send && send_btn.clicked() {
                            if let Some(m) = &model {
                                action = Some(state.send(m, &chat.thinking_level));
                            }
                        }
                    });
            });
        let _ = composer_mentions::popup(state, ui, box_resp.rect(), busy);
    });
    action
}
