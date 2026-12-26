//! Flat 12px inline Swarm card rendered directly inside the assistant's response turn,
//! aligned 1:1 with Piazza's native `FileChangeCard` hairline surface language.
use cpui::{CursorIcon, IconName, Rect, Sizing, Ui};

use super::{
    model::{MemberStatus, SwarmPhase, SwarmUiAction, SwarmView},
    pixel_bee,
};
use crate::{chat_ui::motion, skin};

pub fn render(ui: &mut Ui<'_>, view: &SwarmView, collapsed: bool) -> Option<SwarmUiAction> {
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    let running = view.phase == SwarmPhase::Running;
    let active = view.phase != SwarmPhase::Ended;
    let done = view.done_tasks();
    let total = view.active_tasks();
    let ratio = if total > 0 {
        (done as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let working_count = view
        .members
        .iter()
        .filter(|m| m.status == MemberStatus::Working)
        .count();
    let blocked_count = view
        .members
        .iter()
        .filter(|m| m.status == MemberStatus::Blocked)
        .count();
    let unlanded = view.unlanded_workers();
    let honey = pixel_bee::queen_color();

    let (dot_color, phase_label) = match view.phase {
        SwarmPhase::Running if blocked_count > 0 => {
            (colors.diff_del, format!("运行中 · {blocked_count} 只受阻"))
        }
        SwarmPhase::Running if working_count > 0 => {
            (honey, format!("运行中 · {working_count} 只并行中"))
        }
        SwarmPhase::Running => (honey, "蜂群待命".into()),
        SwarmPhase::Paused => (colors.orange_access, "已暂停 · 改动已保留".into()),
        SwarmPhase::Ended => (colors.tertiary, "已完成".into()),
    };

    let mut action = None;

    // Collapsed 1-line bar for finished swarms.
    if collapsed && view.phase == SwarmPhase::Ended {
        ui.column().w_fill().pt(2.0).pb(layout.message_gap).children(|ui| {
            ui.row()
                .w_fill()
                .px(12.0)
                .py(7.0)
                .gap(8.0)
                .items_center()
                .rounded(layout.card)
                .border(1, colors.border)
                .bg(colors.surface)
                .children(|ui| {
                    pixel_bee::render_hive_glyph(ui, 14.0, colors.tertiary);
                    ui.text(&view.goal)
                        .text_size(12.5)
                        .font_medium()
                        .text_color(colors.secondary)
                        .truncate()
                        .w_fill();
                    if unlanded > 0 {
                        ui.text(format!("{unlanded} 组待落地"))
                            .text_size(11.5)
                            .text_color(colors.orange_access)
                            .no_shrink();
                    }
                    if ghost_btn(ui, "展开") {
                        action = Some(SwarmUiAction::ToggleCardCollapse);
                    }
                    if open_hive_btn(ui) {
                        action = Some(SwarmUiAction::OpenPanel);
                    }
                });
        });
        return action;
    }

    ui.column().w_fill().pt(2.0).pb(layout.message_gap).children(|ui| {
        motion::rise_in(ui, ("swarm-card", &view.id), |ui| {
            ui.column()
                .w_fill()
                .rounded(layout.card)
                .border(1, colors.border)
                .bg(colors.surface)
                .children(|ui| {
                    // Header row: 28px monochrome hive badge + goal + quiet status + minimal actions
                    ui.row()
                        .w_fill()
                        .px(14.0)
                        .py(10.0)
                        .gap(10.0)
                        .items_center()
                        .children(|ui| {
                            let badge_bg = if active {
                                honey.alpha(if dark { 0.14 } else { 0.12 })
                            } else {
                                colors.code
                            };
                            let badge_fg = if active { honey } else { colors.secondary };
                            ui.row()
                                .size(28.0, 28.0)
                                .center()
                                .rounded(layout.item_radius)
                                .bg(badge_bg)
                                .children(|ui| {
                                    pixel_bee::render_hive_glyph(ui, 15.0, badge_fg);
                                });
                            ui.column().fill().gap(2.0).children(|ui| {
                                ui.text(&view.goal)
                                    .text_size(13.0)
                                    .font_medium()
                                    .text_color(colors.primary)
                                    .truncate();
                                ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                                    ui.canvas(5.5, 5.5).passive().paint(move |p| {
                                        p.rounded(Rect::new(0.0, 0.0, 5.5, 5.5), 2.75, dot_color);
                                    });
                                    ui.text(&phase_label)
                                        .text_size(11.5)
                                        .text_color(colors.tertiary)
                                        .no_shrink();
                                    if total > 0 {
                                        ui.text("·")
                                            .text_size(11.5)
                                            .text_color(colors.tertiary)
                                            .no_shrink();
                                        ui.text(format!("{done}/{total}"))
                                            .mono()
                                            .text_size(11.0)
                                            .text_color(colors.secondary)
                                            .no_shrink();
                                    }
                                    if unlanded > 0 {
                                        ui.text("·")
                                            .text_size(11.5)
                                            .text_color(colors.tertiary)
                                            .no_shrink();
                                        ui.text(format!("{unlanded} 组待落地"))
                                            .text_size(11.5)
                                            .text_color(colors.orange_access)
                                            .no_shrink();
                                    }
                                });
                            });

                            ui.row().gap(4.0).items_center().children(|ui| {
                                if running {
                                    if ghost_btn(ui, "暂停") {
                                        action = Some(SwarmUiAction::Pause);
                                    }
                                } else if view.phase == SwarmPhase::Paused {
                                    if ghost_btn(ui, "继续") {
                                        action = Some(SwarmUiAction::Resume);
                                    }
                                } else if view.phase == SwarmPhase::Ended {
                                    if ghost_btn(ui, "收起") {
                                        action = Some(SwarmUiAction::ToggleCardCollapse);
                                    }
                                }
                                if open_hive_btn(ui) {
                                    action = Some(SwarmUiAction::OpenPanel);
                                }
                            });
                        });

                    if !view.members.is_empty() {
                        // Subtle warm honey progress hairline ONLY while active; quiet 1px hairline when ended.
                        let track = colors.border_subtle;
                        ui.canvas(Sizing::FILL, if active { 1.5 } else { 1.0 })
                            .passive()
                            .paint(move |p| {
                                let w = p.size().0;
                                p.rect(Rect::new(0.0, 0.0, w, 1.0), track);
                                if active && ratio > 0.0 {
                                    p.rect(Rect::new(0.0, 0.0, (w * ratio).max(8.0), 1.5), honey);
                                }
                            });

                        // Calm single-row worker roster: soft 6px dot + neutral @name (ZERO 18px noisy pixel bugs!)
                        let focus_hint = if active {
                            view.members
                                .iter()
                                .find(|m| {
                                    m.status == MemberStatus::Blocked
                                        && !m.current_action.is_empty()
                                })
                                .or_else(|| {
                                    view.members.iter().find(|m| {
                                        m.status == MemberStatus::Working
                                            && !m.current_action.is_empty()
                                    })
                                })
                                .map(|m| m.current_action.clone())
                        } else if total > 0 {
                            Some(format!("{done} 项任务已完成"))
                        } else {
                            None
                        };

                        ui.row()
                            .w_fill()
                            .px(10.0)
                            .py(7.0)
                            .gap(8.0)
                            .items_center()
                            .children(|ui| {
                                ui.scroll()
                                    .flex_row()
                                    .w_fill()
                                    .gap(2.0)
                                    .items_center()
                                    .children(|ui| {
                                        for m in &view.members {
                                            let retired = m.status == MemberStatus::Retired
                                                || view.phase == SwarmPhase::Ended;
                                            let dot_col = if retired {
                                                colors.tertiary.alpha(0.45)
                                            } else {
                                                match m.status {
                                                    MemberStatus::Blocked => colors.diff_del,
                                                    MemberStatus::Waiting => colors.orange_access,
                                                    MemberStatus::Working => {
                                                        pixel_bee::worker_color(m.color_index)
                                                    }
                                                    _ => colors.tertiary.alpha(0.6),
                                                }
                                            };
                                            let name_col = if retired {
                                                colors.tertiary
                                            } else if m.status == MemberStatus::Working {
                                                colors.primary
                                            } else {
                                                colors.secondary
                                            };
                                            let (_, chip) = ui
                                                .row()
                                                .px(7.0)
                                                .py(3.0)
                                                .gap(5.5)
                                                .rounded(layout.tree_radius)
                                                .items_center()
                                                .hover(|s| s.bg(colors.hover))
                                                .children_with_response(|ui| {
                                                    ui.canvas(5.5, 5.5).passive().paint(move |p| {
                                                        p.rounded(
                                                            Rect::new(0.0, 0.0, 5.5, 5.5),
                                                            2.75,
                                                            dot_col,
                                                        );
                                                    });
                                                    ui.text(format!("@{}", m.name))
                                                        .text_size(11.5)
                                                        .when(
                                                            !retired
                                                                && m.status
                                                                    == MemberStatus::Working,
                                                            |t| t.font_medium(),
                                                        )
                                                        .text_color(name_col)
                                                        .no_shrink();
                                                });
                                            if chip.hovered() {
                                                ui.set_cursor(CursorIcon::Pointer);
                                            }
                                            if chip.clicked() {
                                                action = Some(SwarmUiAction::InspectWorker(
                                                    m.name.clone(),
                                                ));
                                            }
                                        }
                                    });
                                if let Some(hint) = focus_hint {
                                    ui.row().max_w(180.0).pr(4.0).children(|ui| {
                                        ui.text(hint)
                                            .mono()
                                            .text_size(11.0)
                                            .text_color(colors.tertiary)
                                            .truncate();
                                    });
                                }
                            });
                    }
                });
        });
    });

    action
}

fn ghost_btn(ui: &mut Ui<'_>, label: &str) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .h(25.0)
        .px(8.0)
        .rounded(6.0)
        .items_center()
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.text(label)
                .text_size(12.0)
                .text_color(colors.secondary)
                .no_shrink();
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

fn open_hive_btn(ui: &mut Ui<'_>) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .h(25.0)
        .pl(9.0)
        .pr(7.0)
        .gap(3.0)
        .rounded(6.0)
        .items_center()
        .bg(colors.hover)
        .hover(|s| s.bg(colors.selected))
        .children_with_response(|ui| {
            ui.text("蜂巢")
                .text_size(12.0)
                .font_medium()
                .text_color(colors.primary)
                .no_shrink();
            ui.icon(IconName::ArrowUpRight)
                .size(12)
                .text_color(colors.secondary)
                .passive();
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}
