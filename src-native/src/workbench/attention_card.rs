use std::collections::HashMap;

use cpui::{Color, CursorIcon, IconName, Ui};

use super::{chrome, service::Action};
use crate::{
    form_controls,
    orchestration::domain::{AttentionItem, AttentionKind},
    skin,
};

pub fn render(
    item: &AttentionItem,
    drafts: &mut HashMap<i64, String>,
    ui: &mut Ui<'_>,
    busy: bool,
    compact: bool,
) -> (Option<Action>, bool) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let (badge, accent) = chrome::attention_style(item.kind, dark, &colors);
    let card_bg = if dark {
        colors.agent_panel
    } else {
        colors.surface
    };
    let urgent = matches!(
        item.kind,
        AttentionKind::WatchdogAlert | AttentionKind::AwaitingAnswer | AttentionKind::Blocked
    );
    let border_col = if urgent {
        accent.alpha(if dark { 0.34 } else { 0.26 })
    } else {
        colors.border
    };
    let mut action = None;
    let mut open_detail = false;
    let (summary_text, summary_clipped) = if compact {
        clamp_preview(&item.summary, 92)
    } else {
        (item.summary.clone(), false)
    };
    let suggestion_clamped = item.suggestion.as_ref().map(|s| {
        if compact {
            clamp_preview(s, 92)
        } else {
            (s.clone(), false)
        }
    });
    let was_clipped =
        summary_clipped || suggestion_clamped.as_ref().is_some_and(|(_, c)| *c);

    ui.key(("att", item.task_id, item.attempt), |ui| {
        ui.column()
            .w_fill()
            .min_w(0.0)
            .p(if compact { 11.0 } else { 15.0 })
            .gap(if compact { 7.0 } else { 10.0 })
            .rounded(12.0)
            .bg(card_bg)
            .border(1, border_col)
            .shadow_sm()
            .children(|ui| {
                // Header: crisp dot + category + workspace + ticket id (no avatar clutter)
                ui.row().w_fill().min_w(0.0).items_center().gap(6.0).children(|ui| {
                    chrome::status_dot(ui, accent, urgent);
                    ui.text(badge)
                        .text_size(11.5)
                        .font_semibold()
                        .text_color(accent)
                        .no_shrink();
                    if !compact {
                        let ws = chrome::workspace_name(&item.workspace);
                        ui.text(format!("· {ws}"))
                            .text_size(11.5)
                            .text_color(colors.tertiary)
                            .truncate();
                    }
                    ui.spacer();
                    ui.text(format!("#{}", item.task_id))
                        .text_size(11.0)
                        .text_color(colors.tertiary)
                        .no_shrink();
                });

                // Title
                ui.text(&item.title)
                    .text_size(if compact { 13.0 } else { 14.5 })
                    .font_semibold()
                    .text_color(colors.primary)
                    .w_fill();

                // Summary / Question / Diagnosis
                ui.text(&summary_text)
                    .text_size(if compact { 12.0 } else { 13.0 })
                    .text_color(colors.secondary)
                    .w_fill();

                if let Some(q) = &item.question {
                    if !q.context.trim().is_empty() && !compact {
                        ui.text(&q.context)
                            .text_size(12.0)
                            .text_color(colors.tertiary)
                            .w_fill();
                    }
                    if !q.options.is_empty() {
                        ui.flow().w_fill().gap(6.0).children(|ui| {
                            for opt in &q.options {
                                if action_chip(
                                    ui,
                                    None,
                                    opt,
                                    accent,
                                    accent.alpha(if dark { 0.16 } else { 0.10 }),
                                    true,
                                    busy,
                                ) {
                                    action = Some(Action::AnswerTask(
                                        item.run_id,
                                        item.task_id,
                                        opt.clone(),
                                    ));
                                }
                            }
                        });
                    }
                }

                if let Some((suggestion, _)) = &suggestion_clamped {
                    ui.column()
                        .w_fill()
                        .min_w(0.0)
                        .px(10.0)
                        .py(7.0)
                        .gap(4.0)
                        .rounded(8.0)
                        .bg(colors.agent_canvas)
                        .children(|ui| {
                            ui.text(format!("建议：{suggestion}"))
                                .text_size(11.5)
                                .text_color(colors.secondary)
                                .w_fill();
                            if compact && was_clipped {
                                let (_, detail_link) = ui
                                    .row()
                                    .items_center()
                                    .children_with_response(|ui| {
                                        ui.text("查看详情 →")
                                            .text_size(11.0)
                                            .font_medium()
                                            .text_color(colors.agent_accent);
                                    });
                                if detail_link.hovered() {
                                    ui.set_cursor(CursorIcon::Pointer);
                                }
                                if detail_link.clicked() {
                                    open_detail = true;
                                }
                            }
                        });
                } else if compact && was_clipped {
                    let (_, detail_link) = ui
                        .row()
                        .items_center()
                        .children_with_response(|ui| {
                            ui.text("查看详情 →")
                                .text_size(11.0)
                                .font_medium()
                                .text_color(colors.agent_accent);
                        });
                    if detail_link.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if detail_link.clicked() {
                        open_detail = true;
                    }
                }

                if let Some(mandate) = &item.mandate {
                    if matches!(item.kind, AttentionKind::AwaitingApproval) || !compact {
                        chrome::mandate_chip(ui, mandate);
                    }
                }

                // Inline quick-reply input for AwaitingAnswer / WatchdogAlert
                if matches!(
                    item.kind,
                    AttentionKind::AwaitingAnswer | AttentionKind::WatchdogAlert
                ) {
                    let draft = drafts.entry(item.task_id).or_default();
                    let placeholder = match (item.kind, compact) {
                        (AttentionKind::AwaitingAnswer, true) => "输入回复，回车继续…",
                        (AttentionKind::AwaitingAnswer, false) => "输入你的回复，回车恢复执行…",
                        (_, true) => "输入调整说明…",
                        (_, false) => "补充调整说明，或直接点击下方按建议继续…",
                    };
                    let mut submit_now = false;
                    ui.row().w_fill().min_w(0.0).gap(6.0).items_center().children(|ui| {
                        ui.column().fill().min_w(0.0).children(|ui| {
                            let resp = form_controls::text_input(ui, draft)
                                .compact()
                                .placeholder(placeholder)
                                .disabled(busy)
                                .show();
                            if resp.submitted() && !draft.trim().is_empty() {
                                submit_now = true;
                            }
                        });
                        if action_chip(
                            ui,
                            None,
                            "回复",
                            colors.agent_accent,
                            colors.agent_tint,
                            true,
                            busy || draft.trim().is_empty(),
                        ) {
                            submit_now = true;
                        }
                    });
                    if submit_now {
                        let reply = std::mem::take(draft);
                        action = Some(Action::AnswerTask(item.run_id, item.task_id, reply));
                    }
                }

                if action.is_none() {
                    action = render_actions(item, ui, busy, dark, &colors, accent, compact);
                }
            });
    });

    (action, open_detail)
}

fn clamp_preview(raw: &str, max_chars: usize) -> (String, bool) {
    let flat = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = flat.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        (format!("{head}…"), true)
    } else {
        (head, false)
    }
}

fn render_actions(
    item: &AttentionItem,
    ui: &mut Ui<'_>,
    busy: bool,
    dark: bool,
    colors: &skin::Palette,
    accent: Color,
    compact: bool,
) -> Option<Action> {
    let mut action = None;
    ui.flow().w_fill().gap(6.0).items_center().children(|ui| match item.kind {
        AttentionKind::AwaitingApproval => {
            if action_chip(
                ui,
                Some(IconName::Check),
                "批准执行",
                colors.diff_add,
                colors.diff_add.alpha(if dark { 0.18 } else { 0.11 }),
                true,
                busy,
            ) {
                action = Some(Action::ApproveTask(item.run_id, item.task_id));
            }
            if action_chip(
                ui,
                Some(IconName::Close),
                "拒绝",
                colors.danger_text,
                colors.danger_surface,
                false,
                busy,
            ) {
                action = Some(Action::Cancel(item.run_id, item.task_id));
            }
        }
        AttentionKind::AwaitingAnswer => {
            if action_chip(
                ui,
                None,
                "取消任务",
                colors.danger_text,
                colors.danger_surface,
                false,
                busy,
            ) {
                action = Some(Action::Cancel(item.run_id, item.task_id));
            }
        }
        AttentionKind::WatchdogAlert => {
            if let Some(suggestion) = &item.suggestion {
                if action_chip(
                    ui,
                    Some(IconName::Refresh),
                    if compact { "按建议继续" } else { "按建议调整继续" },
                    colors.agent_accent,
                    colors.agent_tint,
                    true,
                    busy,
                ) {
                    action = Some(Action::AnswerTask(
                        item.run_id,
                        item.task_id,
                        format!("请按以下建议调整并继续：{suggestion}"),
                    ));
                }
            }
            if action_chip(
                ui,
                Some(IconName::Refresh),
                "直接重试",
                colors.secondary,
                colors.hover,
                true,
                busy,
            ) {
                action = Some(Action::Retry(item.run_id, item.task_id, item.attempt));
            }
            if action_chip(
                ui,
                None,
                "取消",
                colors.danger_text,
                colors.danger_surface,
                false,
                busy,
            ) {
                action = Some(Action::Cancel(item.run_id, item.task_id));
            }
        }
        AttentionKind::AwaitingReview => {
            if item.can_apply_patch {
                if action_chip(
                    ui,
                    Some(IconName::FileCode),
                    "看 Diff",
                    colors.agent_accent,
                    colors.agent_tint,
                    true,
                    busy,
                ) {
                    action = Some(Action::Patch(item.run_id, item.task_id, item.attempt));
                }
                if item.applied_ref.is_none() {
                    if action_chip(
                        ui,
                        Some(IconName::Check),
                        "应用到工作区",
                        colors.diff_add,
                        colors.diff_add.alpha(if dark { 0.18 } else { 0.11 }),
                        true,
                        busy,
                    ) {
                        action = Some(Action::ApplyPatch(item.run_id, item.task_id, item.attempt));
                    }
                    if action_chip(
                        ui,
                        Some(IconName::ArrowUpRight),
                        "建分支提交",
                        colors.secondary,
                        colors.hover,
                        true,
                        busy,
                    ) {
                        action = Some(Action::CreateBranch(
                            item.run_id,
                            item.task_id,
                            item.attempt,
                        ));
                    }
                }
            }
            if item.needs_local_test
                && action_chip(
                    ui,
                    Some(IconName::Terminal),
                    "允许本地测试",
                    accent,
                    accent.alpha(if dark { 0.16 } else { 0.10 }),
                    true,
                    busy,
                )
            {
                action = Some(Action::Test(item.run_id, item.task_id, item.attempt));
            }
            if action_chip(
                ui,
                None,
                "归档",
                colors.secondary,
                colors.hover,
                false,
                busy,
            ) {
                action = Some(Action::AcceptReview(item.run_id, item.task_id));
            }
        }
        AttentionKind::Blocked => {
            if item.needs_local_test
                && action_chip(
                    ui,
                    Some(IconName::Terminal),
                    "允许本地测试",
                    chrome::amber_accent(dark),
                    chrome::amber_accent(dark).alpha(if dark { 0.16 } else { 0.10 }),
                    true,
                    busy,
                )
            {
                action = Some(Action::Test(item.run_id, item.task_id, item.attempt));
            }
            if action_chip(
                ui,
                Some(IconName::Refresh),
                "重试",
                colors.agent_accent,
                colors.agent_tint,
                true,
                busy,
            ) {
                action = Some(Action::Retry(item.run_id, item.task_id, item.attempt));
            }
        }
    });
    action
}

pub fn action_chip(
    ui: &mut Ui<'_>,
    icon: Option<IconName>,
    label: &str,
    fg: Color,
    tint: Color,
    filled: bool,
    disabled: bool,
) -> bool {
    let base_bg = if filled { tint } else { tint.alpha(0.0) };
    let hover_bg = if filled {
        tint.mix(fg, 0.09)
    } else {
        tint
    };
    let (_, resp) = ui
        .row()
        .h(26.0)
        .px(9.0)
        .gap(5.0)
        .items_center()
        .rounded(7.0)
        .bg(base_bg)
        .hover(|s| s.bg(hover_bg))
        .disabled(disabled)
        .children_with_response(|ui| {
            if let Some(ic) = icon {
                ui.icon(ic).size(12).text_color(fg).passive();
            }
            ui.text(label)
                .text_size(11.5)
                .font_medium()
                .text_color(fg)
                .no_shrink();
        });
    if !disabled && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    !disabled && resp.clicked()
}
