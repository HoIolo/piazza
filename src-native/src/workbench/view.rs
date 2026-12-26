use std::collections::{HashMap, HashSet};

use cpui::{CursorIcon, IconName, Ui};

use super::{
    Workbench, WorkbenchTab, attention_card::action_chip, chrome, composer, hud,
    portraits::{self, AgentRole},
    service::Action,
    tasks, welcome,
};
use crate::{
    chat::Chat,
    chat_ui::{UiState, motion},
    markdown,
    orchestration::{
        chat_store::{Suggestion, Turn},
        live_reply::ReplyTarget,
        model::{RunSnapshot, TaskAccess},
        origin::Origin,
        profiles::AgentProfile,
    },
    sessions::ProjectGroup,
    skin, timeline_blocks,
    timeline_live::{
        FADE_H, render_bottom_fade_in_stack, render_jump_button_in_stack, render_top_fade_in_stack,
    },
};

pub fn agent_chat(
    state: &mut Workbench,
    ui: &mut Ui<'_>,
    cwd: &mut String,
    projects: &[ProjectGroup],
    chat: &mut Chat,
    avail: f32,
) -> (Option<Action>, Option<WorkbenchTab>) {
    state.chat_ui.begin_frame();
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let busy = state.is_user_busy();
    let mut action = None;
    let mut open_tab = None;
    let empty = state.snapshot.turns.is_empty()
        && !state
            .snapshot
            .runs
            .iter()
            .any(|run| belongs_to_chat(run, &state.selected));

    // On-demand Right Task Drawer: docks side-by-side on wide windows (>= 920px stage, e.g. 1280px+),
    // and floats smoothly over the right edge on 1024px windows without squeezing the main chat.
    let docked_rail = avail >= 920.0;
    let rail_t = ui.animate("agent-rail-open", if state.show_hud { 1.0 } else { 0.0 });
    let rail_w = if docked_rail {
        hud::HUD_WIDTH * rail_t
    } else {
        0.0
    };
    let main_avail = (avail - rail_w).max(320.0);
    let col_w = (main_avail - layout.gutter * 2.0).clamp(320.0, 760.0);

    ui.stack().fill().children(|ui| {
        ui.row().fill().gap(0.0).children(|ui| {
            // Clean Full-Width Main Conversation Stage (no 40px second toolbar!)
            ui.column()
                .fill()
                .h_fill()
                .items_center()
                .gap(layout.small)
                .children(|ui| {
                    if empty {
                        if let Some(prompt) =
                            welcome::render(ui, &state.cwd, main_avail - layout.gutter * 2.0)
                        {
                            state.draft = prompt;
                        }
                    } else {
                        ui.stack()
                            .w(main_avail)
                            .h_fill()
                            .overflow_hidden()
                            .children(|ui| {
                                let (_, resp) = ui
                                    .scroll()
                                    .stick_to_bottom()
                                    .w(main_avail)
                                    .h_fill()
                                    .items_center()
                                    .pt(layout.thread_inset)
                                    .pb(FADE_H + layout.gutter)
                                    .children_with_response(|ui| {
                                ui.column()
                                    .w_fill()
                                    .items_center()
                                    .gap(18.0)
                                    .children(|ui| {
                                        let attached: HashSet<i64> = state
                                            .snapshot
                                            .turns
                                            .iter()
                                            .filter_map(|t| t.run_id)
                                            .collect();
                                        let turn_ids: HashSet<i64> =
                                            state.snapshot.turns.iter().map(|t| t.id).collect();
                                        let mut deliveries_by_anchor: HashMap<i64, Vec<usize>> =
                                            HashMap::new();
                                        let mut trailing_deliveries: Vec<usize> = Vec::new();
                                        for (idx, t) in state.snapshot.turns.iter().enumerate() {
                                            if t.delivery.is_some() {
                                                let anchor = t.delivery_after.unwrap_or(t.id);
                                                if turn_ids.contains(&anchor) {
                                                    deliveries_by_anchor
                                                        .entry(anchor)
                                                        .or_default()
                                                        .push(idx);
                                                } else {
                                                    trailing_deliveries.push(idx);
                                                }
                                            }
                                        }
                                        let mut pick_prompt = None;

                                        for turn in &state.snapshot.turns {
                                            let run = turn.run_id.and_then(|id| {
                                                state
                                                    .snapshot
                                                    .runs
                                                    .iter()
                                                    .find(|r| r.id == id)
                                            });
                                            if !is_silent_internal_turn(turn) {
                                                ui.key(turn.id, |ui| {
                                                    ui.column().w(col_w).gap(12.0).children(|ui| {
                                                        let mut task_state = tasks::TaskViewState {
                                                            drafts: &mut state.answer_drafts,
                                                            expanded: &mut state.expanded_tasks,
                                                            collapsed: &mut state.collapsed_tasks,
                                                            target: &mut state.target,
                                                            default_expanded: false,
                                                        };
                                                        let (picked, run_action) = render_turn(
                                                            &mut state.chat_ui,
                                                            &state.snapshot.profiles,
                                                            &state.snapshot.live,
                                                            turn,
                                                            run,
                                                            &mut task_state,
                                                            ui,
                                                            col_w,
                                                            busy,
                                                        );
                                                        if let Some(p) = picked {
                                                            pick_prompt = Some(p);
                                                        }
                                                        if let Some(a) = run_action {
                                                            action = Some(a);
                                                        }
                                                    });
                                                });
                                            }

                                            // Anchored final deliveries always render right after their delivery_after turn!
                                            if let Some(indices) = deliveries_by_anchor.get(&turn.id)
                                            {
                                                for &idx in indices {
                                                    let origin = &state.snapshot.turns[idx];
                                                    if let Some(delivery) = &origin.delivery {
                                                        let origin_run =
                                                            origin.run_id.and_then(|id| {
                                                                state
                                                                    .snapshot
                                                                    .runs
                                                                    .iter()
                                                                    .find(|r| r.id == id)
                                                            });
                                                        let deliv_key = format!(
                                                            "agent-deliv:{}",
                                                            origin.run_id.unwrap_or(origin.id)
                                                        );
                                                        ui.key(("deliv", origin.id), |ui| {
                                                            ui.column()
                                                                .w(col_w)
                                                                .gap(10.0)
                                                                .children(|ui| {
                                                                    if let Some(a) =
                                                                        delivery_section(
                                                                            ui,
                                                                            &mut state.chat_ui,
                                                                            &state.snapshot.profiles,
                                                                            &deliv_key,
                                                                            &delivery.reply,
                                                                            origin_run,
                                                                            false,
                                                                            busy,
                                                                            col_w,
                                                                        )
                                                                    {
                                                                        action = Some(a);
                                                                    }
                                                                    if let Some(p) =
                                                                        render_suggestions(
                                                                            ui,
                                                                            &delivery.suggestions,
                                                                        )
                                                                    {
                                                                        pick_prompt = Some(p);
                                                                    }
                                                                });
                                                        });
                                                    }
                                                }
                                            }
                                        }

                                        for idx in trailing_deliveries {
                                            let origin = &state.snapshot.turns[idx];
                                            if let Some(delivery) = &origin.delivery {
                                                let origin_run = origin.run_id.and_then(|id| {
                                                    state
                                                        .snapshot
                                                        .runs
                                                        .iter()
                                                        .find(|r| r.id == id)
                                                });
                                                let deliv_key = format!(
                                                    "agent-deliv:{}",
                                                    origin.run_id.unwrap_or(origin.id)
                                                );
                                                ui.key(("deliv-tail", origin.id), |ui| {
                                                    ui.column().w(col_w).gap(10.0).children(|ui| {
                                                        if let Some(a) = delivery_section(
                                                            ui,
                                                            &mut state.chat_ui,
                                                            &state.snapshot.profiles,
                                                            &deliv_key,
                                                            &delivery.reply,
                                                            origin_run,
                                                            false,
                                                            busy,
                                                            col_w,
                                                        ) {
                                                            action = Some(a);
                                                        }
                                                        if let Some(p) = render_suggestions(
                                                            ui,
                                                            &delivery.suggestions,
                                                        ) {
                                                            pick_prompt = Some(p);
                                                        }
                                                    });
                                                });
                                            }
                                        }

                                        // Streaming live deliveries always land at the very bottom of the chat
                                        for frame in &state.snapshot.live {
                                            if let ReplyTarget::Delivery { run_id, .. } =
                                                frame.target
                                            {
                                                if !attached.contains(&run_id)
                                                    || state.snapshot.turns.iter().any(|t| {
                                                        t.run_id == Some(run_id)
                                                            && t.delivery.is_some()
                                                    })
                                                {
                                                    continue;
                                                }
                                                let run_ref = state
                                                    .snapshot
                                                    .runs
                                                    .iter()
                                                    .find(|r| r.id == run_id);
                                                let deliv_key = format!("agent-deliv:{run_id}");
                                                ui.key(("live-deliv", run_id), |ui| {
                                                    ui.column().w(col_w).children(|ui| {
                                                        let _ = delivery_section(
                                                            ui,
                                                            &mut state.chat_ui,
                                                            &state.snapshot.profiles,
                                                            &deliv_key,
                                                            &frame.text,
                                                            run_ref,
                                                            true,
                                                            busy,
                                                            col_w,
                                                        );
                                                    });
                                                });
                                            }
                                        }

                                        if let Some(p) = pick_prompt {
                                            state.draft = p;
                                        }

                                        for run in &state.snapshot.runs {
                                            if attached.contains(&run.id)
                                                || !belongs_to_chat(run, &state.selected)
                                            {
                                                continue;
                                            }
                                            ui.column().w(col_w).children(|ui| {
                                                let mut task_state = tasks::TaskViewState {
                                                    drafts: &mut state.answer_drafts,
                                                    expanded: &mut state.expanded_tasks,
                                                    collapsed: &mut state.collapsed_tasks,
                                                    target: &mut state.target,
                                                    default_expanded: false,
                                                };
                                                if let Some(a) = tasks::ui(
                                                    run,
                                                    &state.snapshot.profiles,
                                                    &mut task_state,
                                                    ui,
                                                    busy,
                                                ) {
                                                    action = Some(a);
                                                }
                                            });
                                        }
                                    });
                            });
                                let srect = ui.scroll_rect(&resp);
                                if srect.w > 0.0 && srect.h > FADE_H * 2.0 {
                                    render_top_fade_in_stack(ui, main_avail, colors.stage_bg, &resp);
                                    render_bottom_fade_in_stack(ui, main_avail, colors.stage_bg);
                                }
                                render_jump_button_in_stack(ui, &resp, busy, false);
                            });
                    }

                    // Bottom Composer + Whisper-quiet Attention Bar (ONLY when drawer closed & pending items exist)
                    ui.column().w(col_w).gap(layout.small).children(|ui| {
                        if !state.show_hud && !state.snapshot.attention.is_empty() {
                            if pinned_attention_strip(state, ui) {
                                state.show_hud = true;
                            }
                        }
                        if let Some(note) = &state.notice {
                            chrome::notice_banner(ui, note);
                        }
                        if let Some(error) = &state.error {
                            timeline_blocks::error_banner(ui, error);
                        }
                        let placeholder = if empty {
                            "描述目标，输入 @ 指定 Agent 角色或引用文件…"
                        } else {
                            "继续补充要求，或输入 @ 指定角色 / 引用文件…"
                        };
                        if let Some(a) = composer::composer_box(
                            state,
                            ui,
                            cwd,
                            projects,
                            chat,
                            busy,
                            placeholder,
                        ) {
                            action = Some(a);
                        }
                    });
                });

            // Docked Smoothly Animated Right Task Drawer (wide windows >= 1220px)
            if docked_rail && rail_w > 1.0 {
                let slide_x = (hud::HUD_WIDTH - rail_w).max(0.0);
                ui.row()
                    .w(rail_w)
                    .h_fill()
                    .overflow_hidden()
                    .gap(0.0)
                    .children(|ui| {
                        ui.row()
                            .w(hud::HUD_WIDTH)
                            .h_fill()
                            .offset(slide_x, 0.0)
                            .opacity(rail_t.clamp(0.0, 1.0))
                            .children(|ui| {
                                let (rail_action, tab) = hud::rail(state, ui, busy);
                                if let Some(a) = rail_action {
                                    action = Some(a);
                                }
                                if tab.is_some() {
                                    open_tab = tab;
                                }
                            });
                    });
            }
        });

        // Floating Slide-Over Task Drawer on standard/narrow windows (never squeezes chat!)
        if !docked_rail && rail_t > 0.02 {
            let slide_x = (1.0 - rail_t) * hud::HUD_WIDTH;
            let backdrop_a = (rail_t * 0.16).clamp(0.0, 0.16);
            ui.row().fill().gap(0.0).children(|ui| {
                let (_, scrim) = ui
                    .column()
                    .fill()
                    .h_fill()
                    .bg(cpui::Color::hex(0x000000).alpha(backdrop_a))
                    .children_with_response(|_| {});
                if scrim.clicked() {
                    state.show_hud = false;
                }
                ui.row()
                    .w(hud::HUD_WIDTH)
                    .h_fill()
                    .offset(slide_x, 0.0)
                    .opacity(rail_t.clamp(0.0, 1.0))
                    .shadow_lg()
                    .children(|ui| {
                        let (rail_action, tab) = hud::rail(state, ui, busy);
                        if let Some(a) = rail_action {
                            action = Some(a);
                        }
                        if tab.is_some() {
                            open_tab = tab;
                        }
                    });
            });
        }
    });

    (action, open_tab)
}

/// Watchdog automatic nudges and auto-filled "按建议继续" clicks stay inside the ticket's
/// expandable activity trace so the main conversation remains crisp and readable.
fn is_silent_internal_turn(turn: &Turn) -> bool {
    if turn.message.starts_with("[Watchdog 纠偏提示]") {
        return true;
    }
    let is_answer_echo = turn.run_id.is_none()
        && turn.target_task_id.is_some()
        && turn
            .reply
            .as_deref()
            .is_some_and(|r| r.starts_with("已将你的回复交给工单 #"));
    if is_answer_echo
        && (turn.message.starts_with("请按以下建议调整并继续：")
            || turn.message.starts_with("请按看门狗建议调整并继续："))
    {
        return true;
    }
    false
}

fn is_manual_answer_turn(turn: &Turn) -> bool {
    turn.run_id.is_none()
        && turn.target_task_id.is_some()
        && turn
            .reply
            .as_deref()
            .is_some_and(|r| r.starts_with("已将你的回复交给工单 #"))
}

fn belongs_to_chat(run: &RunSnapshot, selected: &str) -> bool {
    !selected.is_empty()
        && matches!(&run.origin, Origin::Conversation { session_id } if session_id == selected)
}

fn pinned_attention_strip(state: &Workbench, ui: &mut Ui<'_>) -> bool {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let amber = chrome::amber_accent(dark);
    let count = state.snapshot.attention.len();
    let first = &state.snapshot.attention[0];
    let (_, row) = ui
        .row()
        .w_fill()
        .px(12.0)
        .py(7.0)
        .gap(8.0)
        .items_center()
        .rounded(10.0)
        .bg(amber.alpha(if dark { 0.14 } else { 0.08 }))
        .border(1, amber.alpha(0.28))
        .hover(|s| s.bg(amber.alpha(if dark { 0.20 } else { 0.12 })))
        .children_with_response(|ui| {
            chrome::status_dot(ui, amber, true);
            ui.text(format!("{count} 项待处理"))
                .text_size(12.0)
                .font_semibold()
                .text_color(amber)
                .no_shrink();
            ui.text(&first.title)
                .text_size(12.0)
                .text_color(colors.secondary)
                .truncate()
                .w_fill();
            ui.text("查看 →")
                .text_size(12.0)
                .font_medium()
                .text_color(amber)
                .no_shrink();
        });
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    row.clicked()
}

#[allow(clippy::too_many_arguments)]
fn render_turn(
    chat_ui: &mut UiState,
    profiles: &[AgentProfile],
    live: &[crate::orchestration::live_reply::LiveReply],
    turn: &Turn,
    run: Option<&RunSnapshot>,
    task_state: &mut tasks::TaskViewState<'_>,
    ui: &mut Ui<'_>,
    width: f32,
    busy: bool,
) -> (Option<String>, Option<Action>) {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let mut picked = None;
    let mut action = None;

    // Compact reply note for manual inline ticket answers (no robotic Router echo!)
    if is_manual_answer_turn(turn) {
        let tid = turn.target_task_id.unwrap_or_default();
        let flat = turn.message.split_whitespace().collect::<Vec<_>>().join(" ");
        ui.row().w_fill().justify_end().children(|ui| {
            ui.row()
                .max_w(width * 0.72)
                .px(12.0)
                .py(7.0)
                .gap(6.0)
                .items_center()
                .rounded(10.0)
                .bg(colors.bubble)
                .children(|ui| {
                    ui.text(format!("↳ 回复工单 #{tid}："))
                        .text_size(12.0)
                        .font_medium()
                        .text_color(colors.agent_accent)
                        .no_shrink();
                    ui.text(flat)
                        .text_size(12.5)
                        .text_color(colors.primary)
                        .truncate();
                });
        });
        return (None, None);
    }

    // Standard User Bubble (matches Dev Chat's exact right-aligned bubble)
    ui.row().w_fill().justify_end().children(|ui| {
        ui.column()
            .max_w(width * 0.70)
            .px(16.0)
            .py(10.0)
            .gap(4.0)
            .rounded(layout.bubble)
            .bg(colors.bubble)
            .children(|ui| {
                if let Some(tid) = turn.target_task_id {
                    ui.text(format!("↳ 补充给工单 #{tid}"))
                        .text_size(11.5)
                        .font_medium()
                        .text_color(colors.agent_accent);
                }
                let body = ui.theme().font_size;
                let (ink, _, _) = crate::markdown_blocks::reading_ink(dark);
                ui.text(&turn.message)
                    .text_size(body)
                    .line_height(1.55)
                    .text_color(ink)
                    .selectable();
            });
    });

    if let Some(error) = &turn.error {
        timeline_blocks::error_banner(ui, error);
    }

    let live_reply = live
        .iter()
        .find(|f| matches!(f.target, ReplyTarget::Reply { turn_id } if turn_id == turn.id));
    let live_text = live_reply
        .map(|f| f.text.as_str())
        .filter(|s| !s.is_empty());
    let non_empty_reply = turn
        .reply
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let has_response_block =
        turn.state == "planning" || non_empty_reply.is_some() || live_text.is_some();
    if has_response_block {
        let waiting = turn.state == "planning" && non_empty_reply.is_none() && live_text.is_none();
        ui.row().w_fill().items_center().gap(8.0).children(|ui| {
            portraits::circle(ui, AgentRole::Commander, 24.0);
            ui.text("Super Agent")
                .text_size(12.5)
                .font_semibold()
                .text_color(colors.primary)
                .no_shrink();
            if waiting {
                let hi = colors.primary.alpha(if dark { 0.94 } else { 0.96 });
                ui.text("·")
                    .text_size(12.5)
                    .text_color(colors.tertiary)
                    .no_shrink();
                motion::shimmer_text(ui, "正在思考…", 13.0, colors.tertiary, hi);
            }
        });
    }

    let stream_key = format!("agent-turn:{}", turn.id);
    if let Some(reply) = non_empty_reply {
        markdown::ui_streaming(ui, Some(chat_ui), Some(&stream_key), reply, false);
    } else if let Some(text) = live_text {
        markdown::ui_streaming(ui, Some(chat_ui), Some(&stream_key), text, true);
    }

    if let Some(run) = run {
        if let Some(a) = tasks::ui(run, profiles, task_state, ui, busy) {
            action = Some(a);
        }
    }

    if turn.delivery.is_none() && !turn.suggestions.is_empty() {
        picked = render_suggestions(ui, &turn.suggestions);
    }

    let _ = dark;
    (picked, action)
}

fn render_suggestions(ui: &mut Ui<'_>, suggestions: &[Suggestion]) -> Option<String> {
    if suggestions.is_empty() {
        return None;
    }
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let mut picked = None;
    ui.flow().w_fill().gap(8.0).children(|ui| {
        for s in suggestions {
            let (_, chip) = ui
                .row()
                .px(11.0)
                .py(6.0)
                .gap(6.0)
                .items_center()
                .rounded(999.0)
                .bg(if dark {
                    colors.agent_panel
                } else {
                    colors.surface
                })
                .border(1, colors.border)
                .hover(|st| {
                    st.bg(colors.hover)
                        .border(1, colors.border_strong)
                })
                .children_with_response(|ui| {
                    ui.text(&s.label)
                        .text_size(12.5)
                        .text_color(colors.primary)
                        .no_shrink();
                });
            if chip.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if chip.clicked() {
                picked = Some(s.prompt.clone());
            }
        }
    });
    picked
}

#[allow(clippy::too_many_arguments)]
fn delivery_section(
    ui: &mut Ui<'_>,
    chat_ui: &mut UiState,
    profiles: &[AgentProfile],
    stream_key: &str,
    text: &str,
    run: Option<&RunSnapshot>,
    streaming: bool,
    busy: bool,
    col_w: f32,
) -> Option<Action> {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let bg = if dark {
        colors.agent_panel
    } else {
        colors.surface
    };
    let inner_w = (col_w - 32.0).max(200.0);
    let mut action = None;
    let sole_specialist = run.and_then(|r| {
        let first = r.tasks.first()?.input.agent_id.as_deref()?;
        if r.tasks
            .iter()
            .all(|t| t.input.agent_id.as_deref() == Some(first))
        {
            profiles.iter().find(|p| p.id == first)
        } else {
            None
        }
    });

    ui.column()
        .w(col_w)
        .p(16.0)
        .gap(10.0)
        .rounded(12.0)
        .bg(bg)
        .border(1, colors.border)
        .shadow_sm()
        .children(|ui| {
            ui.row().w(inner_w).items_center().gap(8.0).children(|ui| {
                if let Some(prof) = sole_specialist {
                    portraits::circle_for_profile(ui, Some(prof), None, &prof.access, 24.0);
                } else {
                    portraits::circle(ui, AgentRole::Commander, 24.0);
                }
                ui.text("任务汇报")
                    .text_size(13.0)
                    .font_semibold()
                    .text_color(colors.primary)
                    .no_shrink();
                if let Some(prof) = sole_specialist {
                    chrome::tactical_tag(
                        ui,
                        &format!("@{}", prof.id),
                        colors.agent_accent,
                        colors.agent_tint,
                    );
                }
                if let Some(r) = run {
                    ui.text(format!("· {}", r.goal))
                        .text_size(12.0)
                        .text_color(colors.tertiary)
                        .truncate()
                        .w_fill();
                }
                if streaming {
                    ui.spinner().size(11.0);
                    ui.text("整理中…")
                        .text_size(11.5)
                        .text_color(colors.tertiary)
                        .no_shrink();
                }
            });

            ui.column().w(inner_w).children(|ui| {
                if streaming && text.trim().is_empty() {
                    let hi = colors.primary.alpha(if dark { 0.94 } else { 0.96 });
                    motion::shimmer_text(ui, "正在整理任务汇报…", 13.5, colors.tertiary, hi);
                } else {
                    markdown::ui_streaming(ui, Some(chat_ui), Some(stream_key), text, streaming);
                }
            });

            // Direct one-click patch actions if this run produced reviewable isolated edits
            if let Some(r) = run {
                let reviewable: Vec<_> = r
                    .tasks
                    .iter()
                    .filter(|t| {
                        matches!(t.input.access, TaskAccess::WorkspaceCopy)
                            && t.applied_ref.is_none()
                            && t.outcome
                                .as_ref()
                                .and_then(|o| o.report())
                                .and_then(|rep| rep.changes.as_ref())
                                .is_some_and(|c| !c.files.is_empty())
                    })
                    .collect();
                if !reviewable.is_empty() {
                    ui.flow().w(inner_w).pt(2.0).gap(6.0).children(|ui| {
                        for t in reviewable {
                            let prefix = if r.tasks.len() > 1 {
                                format!("#{} ", t.id)
                            } else {
                                String::new()
                            };
                            if action_chip(
                                ui,
                                Some(IconName::FileCode),
                                &format!("{prefix}看 Diff"),
                                colors.agent_accent,
                                colors.agent_tint,
                                true,
                                busy,
                            ) {
                                action = Some(Action::Patch(r.id, t.id, t.attempt));
                            }
                            if action_chip(
                                ui,
                                Some(IconName::Check),
                                &format!("{prefix}应用到工作区"),
                                colors.diff_add,
                                colors.diff_add.alpha(if dark { 0.18 } else { 0.11 }),
                                true,
                                busy,
                            ) {
                                action = Some(Action::ApplyPatch(r.id, t.id, t.attempt));
                            }
                            if action_chip(
                                ui,
                                Some(IconName::ArrowUpRight),
                                &format!("{prefix}建分支提交"),
                                colors.secondary,
                                colors.hover,
                                true,
                                busy,
                            ) {
                                action = Some(Action::CreateBranch(r.id, t.id, t.attempt));
                            }
                        }
                    });
                }
            }
        });

    action
}
