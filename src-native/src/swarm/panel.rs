//! Right-workspace Swarm («蜂巢») 4-view panel with calm Piazza aesthetic:
//! Minimal underline sub-tabs, softened Pixel Bees, neutral typography, and a clean
//! read-only Message Board whose `@回复` actions prefill the single unified main composer.
use cpui::{CursorIcon, IconName, Rect, Sizing, Ui};

use super::{
    hive_graph,
    model::{
        BoardPost, LandingRecord, MemberStatus, SwarmPhase, SwarmState, SwarmTab, SwarmUiAction,
        SwarmView, TaskStatus, VerifiedState,
    },
    pixel_bee::{self, BeeMood},
};
use crate::{
    chat_ui::{
        motion::{ease, ease_out},
        subagent_card::format_tokens,
        tool_scroll,
    },
    skin,
    skin_tokens::motion_factor,
};

pub fn render(ui: &mut Ui<'_>, state: &mut SwarmState, width: f32) -> Option<SwarmUiAction> {
    let colors = skin::palette(ui.theme().is_dark());
    let Some(view) = state.view.clone() else {
        ui.column().fill().center().gap(10.0).p(24.0).children(|ui| {
            pixel_bee::render_opts(
                ui,
                true,
                pixel_bee::queen_color(),
                BeeMood::Idle,
                44.0,
                false,
                false,
            );
            ui.text("当前会话尚未启动蜂巢")
                .text_size(14.0)
                .font_medium()
                .text_color(colors.primary);
            ui.text("在输入框键入 /swarm 加任务描述，蜂后将自动拆解并派出多只工蜂并行协作。")
                .text_size(12.5)
                .text_color(colors.tertiary);
        });
        return None;
    };

    let mut action = None;
    ui.column().fill().gap(8.0).children(|ui| {
        if let Some(a) = render_top_header(ui, &view) {
            action = Some(a);
        }
        render_subtabs(ui, state, &view);
        if let Some(note) = &state.notice {
            ui.row()
                .w_fill()
                .px(10.0)
                .py(6.0)
                .rounded(7.0)
                .bg(colors.code)
                .border(1, colors.border_subtle)
                .children(|ui| {
                    ui.text(note)
                        .text_size(12.0)
                        .text_color(colors.secondary)
                        .w_fill();
                });
        }
        let body_action = match state.tab {
            SwarmTab::Overview => render_overview(ui, state, &view),
            SwarmTab::Board => render_board(ui, state, &view),
            SwarmTab::Hive => hive_graph::render(ui, state, &view, width),
            SwarmTab::Landings => render_landings(ui, &view),
        };
        if body_action.is_some() {
            action = body_action;
        }
    });
    action
}

fn render_top_header(ui: &mut Ui<'_>, view: &SwarmView) -> Option<SwarmUiAction> {
    let colors = skin::palette(ui.theme().is_dark());
    let mut action = None;
    let (phase_text, dot_col) = match view.phase {
        SwarmPhase::Running => ("运行中", colors.diff_add),
        SwarmPhase::Paused => ("已暂停", colors.orange_access),
        SwarmPhase::Ended => ("已结束", colors.tertiary),
    };
    ui.row()
        .w_fill()
        .px(4.0)
        .pt(2.0)
        .pb(2.0)
        .gap(8.0)
        .items_center()
        .children(|ui| {
            pixel_bee::render_opts(
                ui,
                true,
                pixel_bee::queen_color(),
                BeeMood::from_queen(view.queen.status, view.phase),
                26.0,
                true,
                false,
            );
            ui.column().fill().gap(1.0).children(|ui| {
                ui.row().w_fill().gap(7.0).items_center().children(|ui| {
                    ui.text("蜂巢协作")
                        .text_size(13.5)
                        .font_semibold()
                        .text_color(colors.primary);
                    ui.row().gap(4.0).items_center().children(|ui| {
                        ui.canvas(5.5, 5.5).passive().paint(move |p| {
                            p.rounded(Rect::new(0.0, 0.0, 5.5, 5.5), 2.75, dot_col);
                        });
                        ui.text(phase_text)
                            .text_size(11.5)
                            .text_color(colors.tertiary);
                    });
                });
                ui.text(&view.goal)
                    .text_size(11.5)
                    .text_color(colors.tertiary)
                    .truncate();
            });
            if view.phase == SwarmPhase::Running {
                if header_pill_btn(ui, "暂停", true) {
                    action = Some(SwarmUiAction::Pause);
                }
                if header_pill_btn(ui, "结束", false) {
                    action = Some(SwarmUiAction::End);
                }
            } else if view.phase == SwarmPhase::Paused {
                if header_pill_btn(ui, "继续", true) {
                    action = Some(SwarmUiAction::Resume);
                }
                if header_pill_btn(ui, "结束", false) {
                    action = Some(SwarmUiAction::End);
                }
            }
        });
    action
}

fn header_pill_btn(ui: &mut Ui<'_>, label: &str, subtle_bg: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .h(26.0)
        .px(9.0)
        .rounded(6.0)
        .items_center()
        .when(subtle_bg, |r| r.bg(colors.hover))
        .hover(|s| s.bg(colors.selected))
        .children_with_response(|ui| {
            ui.text(label)
                .text_size(12.0)
                .when(subtle_bg, |t| t.font_medium())
                .text_color(if subtle_bg {
                    colors.primary
                } else {
                    colors.tertiary
                })
                .no_shrink();
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

/// Minimal underline tab strip matching Piazza's airy top-level aesthetic.
fn render_subtabs(ui: &mut Ui<'_>, state: &mut SwarmState, view: &SwarmView) {
    let colors = skin::palette(ui.theme().is_dark());
    let board_n = view.board.len();
    let landing_n = view.landings.len() + view.unlanded_workers();
    let tabs = [
        (SwarmTab::Overview, "概览".to_owned()),
        (
            SwarmTab::Board,
            if board_n > 0 {
                format!("留言板 {board_n}")
            } else {
                "留言板".into()
            },
        ),
        (SwarmTab::Hive, "蜂巢图".to_owned()),
        (
            SwarmTab::Landings,
            if landing_n > 0 {
                format!("落地记录 {landing_n}")
            } else {
                "落地记录".into()
            },
        ),
    ];
    ui.column().w_fill().gap(0.0).children(|ui| {
        ui.row()
            .w_fill()
            .px(4.0)
            .gap(16.0)
            .items_center()
            .children(|ui| {
                for (tab, label) in tabs {
                    let active = state.tab == tab;
                    let (_, btn) = ui
                        .column()
                        .gap(6.0)
                        .pt(2.0)
                        .children_with_response(|ui| {
                            ui.text(label)
                                .text_size(12.5)
                                .when(active, |t| t.font_medium())
                                .text_color(if active {
                                    colors.primary
                                } else {
                                    colors.tertiary
                                })
                                .no_shrink();
                            let bar_col = if active {
                                colors.primary
                            } else {
                                colors.canvas.alpha(0.0)
                            };
                            ui.canvas(Sizing::FILL, 1.5).passive().paint(move |p| {
                                p.rect(Rect::new(0.0, 0.0, p.size().0, 1.5), bar_col);
                            });
                        });
                    if btn.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if btn.clicked() {
                        state.tab = tab;
                    }
                }
            });
        crate::chat_ui::divider(ui, colors.border_subtle);
    });
}

fn render_overview(
    ui: &mut Ui<'_>,
    state: &mut SwarmState,
    view: &SwarmView,
) -> Option<SwarmUiAction> {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let done = view.done_tasks();
    let total = view.active_tasks();
    let ratio = if total > 0 {
        (done as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ws_label = if view.workspace == "shared" {
        "共用目录"
    } else {
        "独立工作副本"
    };
    let running = view.phase == SwarmPhase::Running;

    ui.stack().fill().children(|ui| {
        let (_, scroll) = ui.scroll().fill().gap(12.0).children_with_response(|ui| {
            // 1. Goal & progress card
            ui.column()
                .w_fill()
                .p(12.0)
                .gap(8.0)
                .rounded(layout.card)
                .bg(colors.surface)
                .border(1, colors.border)
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(6.0).children(|ui| {
                        ui.text("总目标")
                            .text_size(11.5)
                            .text_color(colors.tertiary);
                        ui.spacer();
                        let mut meta = vec![ws_label.to_owned()];
                        if view.total_tokens() > 0 {
                            meta.push(format_tokens(view.total_tokens()));
                        }
                        ui.text(meta.join(" · "))
                            .mono()
                            .text_size(11.0)
                            .text_color(colors.tertiary);
                    });
                    ui.text(&view.goal)
                        .text_size(13.0)
                        .font_medium()
                        .text_color(colors.primary);
                    if total > 0 {
                        ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                            let track = colors.border_subtle;
                            let fill_c = if running {
                                pixel_bee::queen_color()
                            } else {
                                colors.secondary
                            };
                            ui.canvas(Sizing::FILL, 4.0).passive().paint(move |p| {
                                let w = p.size().0;
                                p.rounded(Rect::new(0.0, 0.0, w, 4.0), 2.0, track);
                                if ratio > 0.0 {
                                    p.rounded(
                                        Rect::new(0.0, 0.0, (w * ratio).max(4.0), 4.0),
                                        2.0,
                                        fill_c,
                                    );
                                }
                            });
                            ui.text(format!("{done}/{total}"))
                                .mono()
                                .text_size(11.0)
                                .text_color(colors.tertiary)
                                .no_shrink();
                        });
                    }
                    if !view.summary.is_empty() && view.phase == SwarmPhase::Ended {
                        ui.text(&view.summary)
                            .text_size(12.0)
                            .text_color(colors.secondary)
                            .selectable();
                    }
                });

            // 2. Member strip (click worker to filter tasks)
            ui.column().w_fill().gap(6.0).children(|ui| {
                ui.row().w_fill().px(2.0).items_center().children(|ui| {
                    ui.text(format!("蜂群成员（{} 只工蜂）", view.members.len()))
                        .text_size(11.5)
                        .text_color(colors.tertiary);
                    ui.spacer();
                    if state.filter_worker.is_some() {
                        let (_, clr) = ui
                            .row()
                            .px(6.0)
                            .py(2.0)
                            .rounded(5.0)
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                ui.text("显示全部")
                                    .text_size(11.5)
                                    .text_color(colors.primary);
                            });
                        if clr.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if clr.clicked() {
                            state.filter_worker = None;
                        }
                    }
                });
                ui.scroll().flex_row().w_fill().gap(6.0).pb(2.0).children(|ui| {
                    for m in &view.members {
                        let selected = state.filter_worker.as_deref() == Some(m.name.as_str());
                        let retired =
                            m.status == MemberStatus::Retired || view.phase == SwarmPhase::Ended;
                        let col = pixel_bee::worker_color(m.color_index);
                        let mood = BeeMood::from_worker(m.status, view.phase);
                        let st_col = match m.status {
                            MemberStatus::Working if !retired => colors.diff_add,
                            MemberStatus::Waiting if !retired => colors.orange_access,
                            MemberStatus::Blocked if !retired => colors.diff_del,
                            _ => colors.tertiary,
                        };
                        let (_, tile) = ui
                            .column()
                            .w(84.0)
                            .p(8.0)
                            .gap(4.0)
                            .center()
                            .rounded(layout.card)
                            .bg(if selected { colors.selected } else { colors.surface })
                            .border(
                                1,
                                if selected {
                                    colors.border_strong
                                } else {
                                    colors.border_subtle
                                },
                            )
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                pixel_bee::render_opts(ui, false, col, mood, 30.0, true, false);
                                ui.text(format!("@{}", m.name))
                                    .text_size(11.5)
                                    .font_medium()
                                    .text_color(if retired {
                                        colors.tertiary
                                    } else {
                                        colors.primary
                                    })
                                    .truncate();
                                ui.text(m.status.label())
                                    .text_size(10.5)
                                    .text_color(st_col);
                            });
                        if tile.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if tile.clicked() {
                            state.filter_worker = if selected {
                                None
                            } else {
                                Some(m.name.clone())
                            };
                        }
                    }
                });
            });

            // 3. Calm task list (neutral @worker tag, zero rainbow text)
            ui.column().w_fill().gap(6.0).children(|ui| {
                ui.text(match &state.filter_worker {
                    Some(w) => format!("@{w} 的任务"),
                    None => "任务清单".into(),
                })
                .text_size(11.5)
                .text_color(colors.tertiary);
                ui.column()
                    .w_fill()
                    .rounded(layout.card)
                    .bg(colors.surface)
                    .border(1, colors.border)
                    .children(|ui| {
                        let shown: Vec<_> = view
                            .tasks
                            .iter()
                            .filter(|t| {
                                state
                                    .filter_worker
                                    .as_deref()
                                    .is_none_or(|w| t.worker.as_deref() == Some(w))
                            })
                            .collect();
                        if shown.is_empty() {
                            ui.row().w_fill().p(12.0).center().children(|ui| {
                                ui.text("暂无匹配任务")
                                    .text_size(12.0)
                                    .text_color(colors.tertiary);
                            });
                        } else {
                            for (idx, task) in shown.iter().enumerate() {
                                if idx > 0 {
                                    crate::chat_ui::divider(ui, colors.border_subtle);
                                }
                                ui.row()
                                    .w_fill()
                                    .px(12.0)
                                    .py(8.0)
                                    .gap(8.0)
                                    .items_center()
                                    .children(|ui| {
                                        match task.status {
                                            TaskStatus::Done => {
                                                ui.icon(IconName::Check)
                                                    .size(13)
                                                    .text_color(colors.diff_add)
                                                    .passive();
                                            }
                                            TaskStatus::InProgress => {
                                                ui.spinner().size(12.0);
                                            }
                                            TaskStatus::Cancelled => {
                                                ui.icon(IconName::Close)
                                                    .size(12)
                                                    .text_color(colors.tertiary)
                                                    .passive();
                                            }
                                            TaskStatus::Pending => {
                                                ui.canvas(12.0, 12.0).passive().paint(move |p| {
                                                    p.circle((6.0, 6.0), 4.0, 1.2, colors.border_strong);
                                                });
                                            }
                                        }
                                        ui.text(&task.title)
                                            .text_size(12.5)
                                            .text_color(if task.status == TaskStatus::Cancelled {
                                                colors.tertiary
                                            } else {
                                                colors.primary
                                            })
                                            .w_fill();
                                        if let Some(w) = &task.worker {
                                            ui.text(format!("@{w}"))
                                                .mono()
                                                .text_size(11.0)
                                                .text_color(colors.tertiary)
                                                .no_shrink();
                                        }
                                    });
                            }
                        }
                    });
            });
        });
        tool_scroll::fade_edges_in_stack(ui, &scroll, layout.medium, colors.stage_bg, 0.0);
    });
    None
}

/// Clean read-only collaboration stream (ZERO duplicate input box!).
/// Clicking `@回复` prefills `@worker ` right into Piazza's single main composer.
fn render_board(
    ui: &mut Ui<'_>,
    state: &mut SwarmState,
    view: &SwarmView,
) -> Option<SwarmUiAction> {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let mut action = None;

    ui.column().fill().gap(10.0).children(|ui| {
        // Horizontal worker filter pills with member identity dots & smooth active state.
        ui.scroll()
            .flex_row()
            .w_fill()
            .gap(6.0)
            .pb(2.0)
            .items_center()
            .children(|ui| {
                if board_filter_pill(ui, "__all__", None, "全部动态", state.board_filter.is_none())
                {
                    state.board_filter = None;
                }
                for m in &view.members {
                    let active = state.board_filter.as_deref() == Some(m.name.as_str());
                    let dot = pixel_bee::worker_color(m.color_index);
                    if board_filter_pill(ui, &m.name, Some(dot), &format!("@{}", m.name), active) {
                        state.board_filter = (!active).then(|| m.name.clone());
                    }
                }
            });

        let filtered: Vec<&BoardPost> = view
            .board
            .iter()
            .filter(|p| {
                state.board_filter.as_deref().is_none_or(|f| {
                    p.from == f || p.to.iter().any(|t| t == f)
                })
            })
            .collect();

        let swap_t = ui.animate_from(
            ("swarm-board-filter", state.board_filter.as_deref()),
            0.0,
            1.0,
            motion_factor("dur-fast"),
        );
        let swap = ease_out(swap_t);

        ui.stack().fill().children(|ui| {
            let (_, scroll) = ui
                .scroll()
                .stick_to_bottom()
                .fill()
                .gap(10.0)
                .children_with_response(|ui| {
                    ui.column()
                        .w_fill()
                        .pr(8.0)
                        .gap(10.0)
                        .opacity(swap)
                        .offset(0.0, 4.0 * (1.0 - swap))
                        .children(|ui| {
                            if filtered.is_empty() {
                                ui.row().w_fill().p(20.0).center().children(|ui| {
                                    ui.text("暂无匹配动态")
                                        .text_size(12.5)
                                        .text_color(colors.tertiary);
                                });
                            } else {
                                for post in filtered {
                                    ui.key(post.seq, |ui| {
                                        if let Some(a) = render_board_post(ui, post, view) {
                                            action = Some(a);
                                        }
                                    });
                                }
                            }
                        });
                });
            tool_scroll::fade_edges_in_stack(ui, &scroll, layout.medium, colors.stage_bg, 0.0);
        });

        // Calm unified-composer pointer (no duplicate input box!)
        if view.phase != SwarmPhase::Ended {
            let first_active = view
                .members
                .iter()
                .find(|m| m.status != MemberStatus::Retired)
                .map(|m| m.name.clone())
                .unwrap_or_else(|| "all".into());
            ui.row()
                .w_fill()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
                .items_center()
                .rounded(layout.item_radius)
                .bg(colors.code)
                .border(1, colors.border_subtle)
                .children(|ui| {
                    ui.text("统一从中间输入框发送，键入 @工蜂名 可直发留言板并唤醒")
                        .text_size(11.5)
                        .text_color(colors.tertiary)
                        .truncate()
                        .w_fill();
                    let (_, try_btn) = ui
                        .row()
                        .px(6.0)
                        .py(2.0)
                        .rounded(5.0)
                        .hover(|s| s.bg(colors.hover))
                        .children_with_response(|ui| {
                            ui.text(format!("@{first_active} →"))
                                .text_size(11.5)
                                .font_medium()
                                .text_color(colors.primary)
                                .no_shrink();
                        });
                    if try_btn.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if try_btn.clicked() {
                        action = Some(SwarmUiAction::PrefillMention(first_active));
                    }
                });
        }
    });
    action
}

fn board_filter_pill(
    ui: &mut Ui<'_>,
    key: &str,
    dot: Option<cpui::Color>,
    label: &str,
    active: bool,
) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let t = ui.animate_curve(
        ("swarm-board-pill", key),
        f32::from(active),
        motion_factor("dur-fast"),
        ease,
    );
    let bg = colors.hover.alpha(0.0).mix(colors.selected, t);
    let border = colors.border_subtle.mix(colors.border_strong, t);
    let fg = colors.secondary.mix(colors.primary, t);
    let (_, chip) = ui
        .row()
        .h(26.0)
        .px(9.0)
        .gap(5.0)
        .items_center()
        .rounded(999.0)
        .bg(bg)
        .border(1, border)
        .hover(|s| {
            s.bg(if active {
                colors.selected
            } else {
                colors.hover
            })
        })
        .children_with_response(|ui| {
            if let Some(c) = dot {
                ui.canvas(6.0, 6.0).passive().paint(move |p| {
                    p.rounded(Rect::new(0.0, 0.0, 6.0, 6.0), 3.0, c);
                });
            }
            ui.text(label)
                .text_size(11.5)
                .font_medium()
                .text_color(fg)
                .no_shrink();
        });
    if chip.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    chip.clicked()
}

fn render_board_post(ui: &mut Ui<'_>, post: &BoardPost, view: &SwarmView) -> Option<SwarmUiAction> {
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    let mut action = None;
    let md_key = format!("swarm-board:{}:{}", view.id, post.seq);

    if post.intent == "system" {
        ui.row()
            .w_fill()
            .px(12.0)
            .py(8.0)
            .gap(8.0)
            .items_start()
            .rounded(layout.item_radius)
            .bg(colors.code)
            .border(1, colors.border_subtle)
            .children(|ui| {
                ui.row().pt(3.0).children(|ui| {
                    pixel_bee::render_hive_glyph(ui, 13.0, colors.tertiary);
                });
                ui.column().fill().min_w(0.0).children(|ui| {
                    crate::markdown::ui_streaming(ui, None, Some(&md_key), &post.text, false);
                });
            });
        return None;
    }

    let (dot_col, from_label, can_reply) = if post.from == "coordinator" {
        (pixel_bee::queen_color(), "@蜂后".to_owned(), false)
    } else if post.from == "user" {
        (colors.blue_link, "你".to_owned(), false)
    } else if let Some(m) = view.member(&post.from) {
        (
            pixel_bee::worker_color(m.color_index),
            format!("@{}", m.name),
            view.phase != SwarmPhase::Ended && m.status != MemberStatus::Retired,
        )
    } else {
        (colors.tertiary, format!("@{}", post.from), false)
    };

    let (intent_tag, tag_bg, tag_fg) = match post.intent.as_str() {
        "question" => (
            "提问",
            colors.orange_access.alpha(if dark { 0.16 } else { 0.12 }),
            colors.orange_access,
        ),
        "decision" => (
            "决策",
            colors.blue_link.alpha(if dark { 0.16 } else { 0.10 }),
            colors.blue_link,
        ),
        "handoff" => (
            "交接",
            colors.diff_add.alpha(if dark { 0.16 } else { 0.10 }),
            colors.diff_add,
        ),
        _ => ("同步", colors.hover, colors.secondary),
    };

    let collapsible = post.text.chars().count() > 360 || post.text.lines().count() > 10;
    let collapse_key = ("swarm-post-collapsed", view.id.as_str(), post.seq);
    let collapsed = collapsible && ui.local(collapse_key, || false);
    let copied_key = ("swarm-post-copied", view.id.as_str(), post.seq);
    let copied_at = ui.local(copied_key, || None::<std::time::Instant>);
    let copied = copied_at.is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(2));
    let mut toggle_collapse = false;
    let mut do_copy = false;

    ui.column()
        .w_fill()
        .rounded(layout.card)
        .bg(colors.surface)
        .border(1, colors.border)
        .children(|ui| {
            // Crisp card header separated from Markdown body by a subtle hairline.
            ui.row()
                .w_fill()
                .px(12.0)
                .py(8.0)
                .gap(6.0)
                .items_center()
                .children(|ui| {
                    ui.canvas(7.0, 7.0).passive().paint(move |p| {
                        p.rounded(Rect::new(0.0, 0.0, 7.0, 7.0), 3.5, dot_col);
                    });
                    ui.text(from_label)
                        .text_size(12.0)
                        .font_semibold()
                        .text_color(colors.primary)
                        .no_shrink();
                    if !post.to.is_empty() {
                        let to_str = post
                            .to
                            .iter()
                            .map(|t| {
                                if t == "coordinator" {
                                    "@蜂后".into()
                                } else {
                                    format!("@{t}")
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" ");
                        ui.text(format!("→ {to_str}"))
                            .text_size(11.5)
                            .text_color(colors.tertiary)
                            .truncate()
                            .w_fill();
                    } else {
                        ui.spacer();
                    }
                    ui.row()
                        .px(6.0)
                        .py(1.5)
                        .rounded(999.0)
                        .bg(tag_bg)
                        .children(|ui| {
                            ui.text(intent_tag)
                                .text_size(10.5)
                                .font_medium()
                                .text_color(tag_fg)
                                .no_shrink();
                        });
                    let (_, copy_btn) = ui
                        .row()
                        .size(22.0, 22.0)
                        .center()
                        .rounded(5.0)
                        .hover(|s| s.bg(colors.selected))
                        .children_with_response(|ui| {
                            ui.icon(if copied { IconName::Check } else { IconName::Copy })
                                .size(12)
                                .text_color(if copied {
                                    colors.diff_add
                                } else {
                                    colors.tertiary
                                })
                                .passive();
                        });
                    if copy_btn.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if copy_btn.clicked() {
                        do_copy = true;
                    }
                    if collapsible {
                        let (_, fold_btn) = ui
                            .row()
                            .px(5.0)
                            .py(2.0)
                            .rounded(5.0)
                            .hover(|s| s.bg(colors.selected))
                            .children_with_response(|ui| {
                                ui.text(if collapsed { "展开" } else { "收起" })
                                    .text_size(10.5)
                                    .text_color(colors.tertiary)
                                    .no_shrink();
                            });
                        if fold_btn.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if fold_btn.clicked() {
                            toggle_collapse = true;
                        }
                    }
                    if can_reply {
                        let (_, reply) = ui
                            .row()
                            .px(6.0)
                            .py(2.0)
                            .rounded(5.0)
                            .bg(colors.surface)
                            .border(1, colors.border_subtle)
                            .hover(|s| s.bg(colors.selected))
                            .children_with_response(|ui| {
                                ui.text("@回复")
                                    .text_size(10.5)
                                    .font_medium()
                                    .text_color(colors.secondary)
                                    .no_shrink();
                            });
                        if reply.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if reply.clicked() {
                            action = Some(SwarmUiAction::PrefillMention(post.from.clone()));
                        }
                    }
                });

            crate::chat_ui::divider(ui, colors.border_subtle);

            // Full Markdown body with smooth collapse/expand for long messages.
            ui.reveal_height(
                ("swarm-post-body", view.id.as_str(), post.seq),
                !collapsed,
                ease_out,
                |ui| {
                    ui.column()
                        .w_fill()
                        .min_w(0.0)
                        .px(12.0)
                        .py(10.0)
                        .children(|ui| {
                            crate::markdown::ui_streaming(
                                ui,
                                None,
                                Some(&md_key),
                                &post.text,
                                false,
                            );
                        });
                },
            );
            if collapsed {
                let preview: String = post
                    .text
                    .lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("")
                    .trim()
                    .chars()
                    .take(80)
                    .collect();
                let (_, bar) = ui
                    .row()
                    .w_fill()
                    .px(12.0)
                    .py(7.0)
                    .gap(6.0)
                    .items_center()
                    .hover(|s| s.bg(colors.hover))
                    .children_with_response(|ui| {
                        ui.text(preview)
                            .text_size(12.0)
                            .text_color(colors.tertiary)
                            .truncate()
                            .w_fill();
                        ui.text("点击展开")
                            .text_size(11.0)
                            .text_color(colors.secondary)
                            .no_shrink();
                    });
                if bar.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if bar.clicked() {
                    toggle_collapse = true;
                }
            }
        });

    if do_copy {
        ui.copy_text(&post.text);
        ui.local_mut(copied_key, || None, |slot| {
            *slot = Some(std::time::Instant::now());
        });
        ui.request_repaint_after(std::time::Duration::from_secs(2));
    }
    if toggle_collapse {
        ui.local_mut(collapse_key, || false, |c| *c = !*c);
    }
    action
}

fn render_landings(ui: &mut Ui<'_>, view: &SwarmView) -> Option<SwarmUiAction> {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let mut action = None;
    let pending: Vec<_> = view
        .members
        .iter()
        .filter(|m| !m.unlanded_files.is_empty())
        .collect();

    ui.stack().fill().children(|ui| {
        let (_, scroll) = ui.scroll().fill().gap(10.0).children_with_response(|ui| {
            if !pending.is_empty() {
                ui.text(format!("待落地改动（{} 组）", pending.len()))
                    .text_size(11.5)
                    .text_color(colors.tertiary);
                for m in &pending {
                    let col = pixel_bee::worker_color(m.color_index);
                    ui.column()
                        .w_fill()
                        .p(11.0)
                        .gap(8.0)
                        .rounded(layout.card)
                        .bg(colors.surface)
                        .border(1, colors.border)
                        .children(|ui| {
                            ui.row().w_fill().gap(7.0).items_center().children(|ui| {
                                ui.canvas(7.0, 7.0).passive().paint(move |p| {
                                    p.rounded(Rect::new(0.0, 0.0, 7.0, 7.0), 3.5, col);
                                });
                                ui.text(format!("@{}", m.name))
                                    .text_size(12.5)
                                    .font_semibold()
                                    .text_color(colors.primary);
                                render_verified_tag(ui, m.verified);
                                ui.spacer();
                                if ui.button("落地").small().primary().clicked() {
                                    action = Some(SwarmUiAction::Land(m.name.clone()));
                                }
                                if ui.button("丢弃").small().ghost().clicked() {
                                    action = Some(SwarmUiAction::Discard(m.name.clone()));
                                }
                            });
                            for file in &m.unlanded_files {
                                if clickable_file_row(ui, file) {
                                    action = Some(SwarmUiAction::OpenFile(file.clone()));
                                }
                            }
                        });
                }
            }

            ui.text("落地历史")
                .text_size(11.5)
                .text_color(colors.tertiary);
            if view.landings.is_empty() {
                ui.column()
                    .w_fill()
                    .p(16.0)
                    .center()
                    .rounded(layout.card)
                    .bg(colors.surface)
                    .border(1, colors.border_subtle)
                    .children(|ui| {
                        ui.text(if view.workspace == "shared" {
                            "当前为共用目录模式，改动已直接写入主项目。"
                        } else {
                            "暂无已落地或已丢弃记录"
                        })
                        .text_size(12.0)
                        .text_color(colors.tertiary);
                    });
            } else {
                for rec in view.landings.iter().rev() {
                    if let Some(a) = render_landing_card(ui, rec, view) {
                        action = Some(a);
                    }
                }
            }
        });
        tool_scroll::fade_edges_in_stack(ui, &scroll, layout.medium, colors.stage_bg, 0.0);
    });
    action
}

fn render_landing_card(
    ui: &mut Ui<'_>,
    rec: &LandingRecord,
    view: &SwarmView,
) -> Option<SwarmUiAction> {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let mut action = None;
    let col = view
        .member(&rec.worker)
        .map(|m| pixel_bee::worker_color(m.color_index))
        .unwrap_or(colors.tertiary);
    let (status_label, status_fg) = match rec.status.as_str() {
        "applied" => ("已合回", colors.diff_add),
        "undone" => ("已撤销", colors.tertiary),
        "discarded" => ("已丢弃", colors.tertiary),
        "conflicted" => ("冲突", colors.diff_del),
        _ => ("已记录", colors.secondary),
    };
    ui.column()
        .w_fill()
        .p(11.0)
        .gap(6.0)
        .rounded(layout.card)
        .bg(colors.surface)
        .border(1, colors.border_subtle)
        .children(|ui| {
            ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                ui.canvas(6.5, 6.5).passive().paint(move |p| {
                    p.rounded(Rect::new(0.0, 0.0, 6.5, 6.5), 3.25, col);
                });
                ui.text(format!("@{}", rec.worker))
                    .text_size(12.5)
                    .font_semibold()
                    .text_color(colors.primary);
                ui.text(status_label)
                    .text_size(11.5)
                    .text_color(status_fg);
                render_verified_tag(ui, rec.verified);
                ui.spacer();
                if rec.can_undo && rec.status == "applied" {
                    if ui.button("撤销落地").small().outline().clicked() {
                        action = Some(SwarmUiAction::UndoLanding(rec.id.clone()));
                    }
                }
            });
            if !rec.note.is_empty() {
                ui.text(&rec.note)
                    .text_size(11.5)
                    .text_color(colors.tertiary);
            }
            for file in &rec.files {
                if clickable_file_row(ui, file) {
                    action = Some(if rec.status == "applied" {
                        SwarmUiAction::OpenReview(Some(file.clone()))
                    } else {
                        SwarmUiAction::OpenFile(file.clone())
                    });
                }
            }
        });
    action
}

fn render_verified_tag(ui: &mut Ui<'_>, verified: VerifiedState) {
    let colors = skin::palette(ui.theme().is_dark());
    let fg = match verified {
        VerifiedState::Verified => colors.tertiary,
        VerifiedState::Stale => colors.orange_access,
        VerifiedState::Unverified => colors.tertiary,
    };
    ui.row()
        .px(5.0)
        .py(1.0)
        .rounded(4.0)
        .bg(colors.code)
        .children(|ui| {
            ui.text(verified.label())
                .text_size(10.5)
                .text_color(fg)
                .no_shrink();
        });
}

fn clickable_file_row(ui: &mut Ui<'_>, path: &str) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, row) = ui
        .row()
        .w_fill()
        .px(8.0)
        .py(5.0)
        .gap(6.0)
        .rounded(6.0)
        .items_center()
        .bg(colors.code)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(IconName::FileText)
                .size(12)
                .text_color(colors.tertiary)
                .passive();
            ui.text(path)
                .mono()
                .text_size(11.5)
                .text_color(colors.secondary)
                .truncate()
                .w_fill();
        });
    if row.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    row.clicked()
}
