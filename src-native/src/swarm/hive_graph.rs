//! Spacious, de-noised Flat-Top Hexagonal Honeycomb Topology (`蜂巢图`) with softened
//! Pixel Bees, neutral hairline hex borders (accent only on selected/blocked), and an
//! inspector card with `@回复` prefill for the unified main composer.
use std::f32::consts::PI;

use cpui::{Color, CursorIcon, Rect, Sizing, Stroke, Ui};

use super::{
    model::{MemberStatus, SwarmMember, SwarmPhase, SwarmState, SwarmUiAction, SwarmView},
    pixel_bee::{self, BeeMood},
};
use crate::{
    chat_ui::{
        subagent_card::{format_duration, format_tokens},
        tool_format::tool_verb,
        tool_icons::render_tool_icon,
    },
    skin,
};

struct HexSlot {
    cx: f32,
    cy: f32,
    member_idx: Option<usize>, // None = Queen
}

fn compute_slots(center_x: f32, center_y: f32, radius: f32, count: usize) -> Vec<HexSlot> {
    let mut slots = vec![HexSlot {
        cx: center_x,
        cy: center_y,
        member_idx: None,
    }];
    let step = radius * 1.98;
    let ring1_angles = [-90.0_f32, -30.0, 30.0, 90.0, 150.0, 210.0];
    for (idx, deg) in ring1_angles.iter().enumerate() {
        if idx >= count {
            break;
        }
        let a = deg.to_radians();
        slots.push(HexSlot {
            cx: center_x + step * a.cos(),
            cy: center_y + step * a.sin(),
            member_idx: Some(idx),
        });
    }
    if count > 6 {
        let extra = count - 6;
        let r2 = step * 1.84;
        for i in 0..extra {
            let deg = -90.0 + (360.0 / extra as f32) * i as f32;
            let a = deg.to_radians();
            slots.push(HexSlot {
                cx: center_x + r2 * a.cos(),
                cy: center_y + r2 * a.sin(),
                member_idx: Some(6 + i),
            });
        }
    }
    slots
}

fn hex_vertices(cx: f32, cy: f32, r: f32) -> [(f32, f32); 6] {
    let mut pts = [(0.0, 0.0); 6];
    for (i, pt) in pts.iter_mut().enumerate() {
        let a = (i as f32) * (PI / 3.0);
        *pt = (cx + r * a.cos(), cy + r * a.sin());
    }
    pts
}

fn fill_hex(p: &mut cpui::Painter<'_>, cx: f32, cy: f32, r: f32, fill: Color) {
    let pts = hex_vertices(cx, cy, r - 0.4);
    let top = (cy - r).floor() as i32;
    let bot = (cy + r).ceil() as i32;
    for yi in top..=bot {
        let y = yi as f32 + 0.5;
        let mut xs = [0.0f32; 6];
        let mut n = 0usize;
        for i in 0..6 {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[(i + 1) % 6];
            if (y0 <= y && y1 > y) || (y1 <= y && y0 > y) {
                let t = (y - y0) / (y1 - y0);
                xs[n] = x0 + t * (x1 - x0);
                n += 1;
            }
        }
        if n >= 2 {
            let lo = xs[..n].iter().copied().fold(f32::INFINITY, f32::min);
            let hi = xs[..n].iter().copied().fold(f32::NEG_INFINITY, f32::max);
            if hi > lo {
                p.rect(Rect::new(lo, yi as f32, hi - lo, 1.0), fill);
            }
        }
    }
}

fn draw_hex(
    p: &mut cpui::Painter<'_>,
    cx: f32,
    cy: f32,
    r: f32,
    base: Color,
    fill: Color,
    stroke: Color,
    w: f32,
) {
    fill_hex(p, cx, cy, r, base);
    fill_hex(p, cx, cy, r, fill);
    let edges = hex_vertices(cx, cy, r);
    let strokes: [Stroke; 6] = [
        Stroke::Line(edges[0].0, edges[0].1, edges[1].0, edges[1].1),
        Stroke::Line(edges[1].0, edges[1].1, edges[2].0, edges[2].1),
        Stroke::Line(edges[2].0, edges[2].1, edges[3].0, edges[3].1),
        Stroke::Line(edges[3].0, edges[3].1, edges[4].0, edges[4].1),
        Stroke::Line(edges[4].0, edges[4].1, edges[5].0, edges[5].1),
        Stroke::Line(edges[5].0, edges[5].1, edges[0].0, edges[0].1),
    ];
    p.strokes(&strokes, w, stroke);
}

pub fn render(
    ui: &mut Ui<'_>,
    state: &mut SwarmState,
    view: &SwarmView,
    panel_w: f32,
) -> Option<SwarmUiAction> {
    let dark = ui.theme().is_dark();
    let (layout, colors) = (skin::layout(), skin::palette(dark));
    let canvas_w = (panel_w - 24.0).clamp(270.0, 520.0);
    let compact = view.members.len() > 6;
    let hex_r = if compact { 35.0 } else { 44.0 };
    let canvas_h = if view.members.is_empty() {
        140.0
    } else if compact {
        340.0
    } else {
        296.0
    };
    let slots = compute_slots(canvas_w * 0.5, canvas_h * 0.5, hex_r, view.members.len());
    let selected_name = state.selected_worker.clone();
    let mut next_selected = None;
    let mut action = None;
    let stage_bg = if dark { colors.sidebar } else { colors.context_bar };
    let running = view.phase == SwarmPhase::Running;

    ui.column().fill().gap(10.0).children(|ui| {
        // Calm Honeycomb stage (neutral hairline hexes; accent ONLY on selected / blocked / active queen!)
        ui.column()
            .w_fill()
            .items_center()
            .rounded(layout.card)
            .border(1, colors.border_subtle)
            .bg(stage_bg)
            .p(8.0)
            .children(|ui| {
                ui.stack().size(canvas_w, canvas_h).children(|ui| {
                    let member_meta: Vec<(Color, bool, bool, bool)> = view
                        .members
                        .iter()
                        .map(|m| {
                            let c = if m.status == MemberStatus::Retired
                                || view.phase == SwarmPhase::Ended
                            {
                                Color::hex(pixel_bee::RETIRED_GRAY)
                            } else {
                                pixel_bee::worker_color(m.color_index)
                            };
                            (
                                c,
                                m.status == MemberStatus::Working && running,
                                m.status == MemberStatus::Blocked && running,
                                selected_name.as_deref() == Some(m.name.as_str()),
                            )
                        })
                        .collect();
                    let slot_pts: Vec<(f32, f32, Option<usize>)> =
                        slots.iter().map(|s| (s.cx, s.cy, s.member_idx)).collect();
                    let queen_col = pixel_bee::queen_color();
                    let hex_base = if dark { colors.surface } else { colors.canvas };
                    let hex_idle_fill = if dark {
                        colors.surface
                    } else {
                        colors.context_bar
                    };
                    let hex_idle_stroke = colors.border;
                    let spoke_idle = colors.border;

                    ui.canvas(canvas_w, canvas_h).passive().paint(move |p| {
                        let (qx, qy, _) = slot_pts[0];
                        for &(wx, wy, idx) in slot_pts.iter().skip(1) {
                            let Some(i) = idx else { continue };
                            let (c, working, blocked, _) = member_meta[i];
                            let stroke_col = if blocked {
                                colors.diff_del.alpha(0.6)
                            } else if working {
                                c.alpha(0.45)
                            } else {
                                spoke_idle
                            };
                            p.line((qx, qy), (wx, wy), if working { 1.3 } else { 1.0 }, stroke_col);
                        }
                        // Queen central hex
                        draw_hex(
                            p,
                            qx,
                            qy,
                            hex_r,
                            hex_base,
                            if running {
                                queen_col.alpha(if dark { 0.13 } else { 0.11 })
                            } else {
                                hex_idle_fill
                            },
                            if running {
                                queen_col.alpha(0.55)
                            } else {
                                hex_idle_stroke
                            },
                            1.25,
                        );
                        // Worker hexes: calm neutral hairline by default!
                        for &(wx, wy, idx) in slot_pts.iter().skip(1) {
                            let Some(i) = idx else { continue };
                            let (c, _working, blocked, selected) = member_meta[i];
                            let fill = if selected {
                                if dark {
                                    colors.code
                                } else {
                                    colors.canvas
                                }
                            } else {
                                hex_idle_fill
                            };
                            let border_c = if blocked {
                                colors.diff_del
                            } else if selected {
                                c
                            } else {
                                hex_idle_stroke
                            };
                            draw_hex(
                                p,
                                wx,
                                wy,
                                hex_r * 0.94,
                                hex_base,
                                fill,
                                border_c,
                                if selected { 1.6 } else { 1.05 },
                            );
                        }
                    });

                    // Layer 2: Interactive Softened Pixel Bee nodes with calm neutral labels
                    for slot in &slots {
                        let node_w = hex_r * 1.6;
                        let node_h = hex_r * 1.38;
                        let ox = slot.cx - node_w * 0.5;
                        let oy = slot.cy - node_h * 0.5;
                        if let Some(idx) = slot.member_idx {
                            let m = &view.members[idx];
                            let retired =
                                m.status == MemberStatus::Retired || view.phase == SwarmPhase::Ended;
                            let mood = BeeMood::from_worker(m.status, view.phase);
                            let bee_col = pixel_bee::worker_color(m.color_index);
                            let selected = selected_name.as_deref() == Some(m.name.as_str());
                            let (_, hit) = ui
                                .column()
                                .size(node_w, node_h)
                                .offset(ox, oy)
                                .center()
                                .gap(2.0)
                                .children_with_response(|ui| {
                                    ui.stack().size(32.0, 30.0).children(|ui| {
                                        ui.row().size(32.0, 30.0).center().children(|ui| {
                                            pixel_bee::render_opts(
                                                ui,
                                                false,
                                                bee_col,
                                                mood,
                                                if compact { 24.0 } else { 28.0 },
                                                true,
                                                false,
                                            );
                                        });
                                        // Clean minimal status pill dot perched neatly without clipping hex border
                                        if !retired && m.status == MemberStatus::Blocked {
                                            ui.row()
                                                .size(13.0, 13.0)
                                                .center()
                                                .rounded(999.0)
                                                .bg(colors.diff_del)
                                                .offset(21.0, -1.0)
                                                .children(|ui| {
                                                    ui.text("!")
                                                        .text_size(9.5)
                                                        .font_bold()
                                                        .text_color(Color::hex(0xFFFFFF));
                                                });
                                        } else if !retired && m.status == MemberStatus::Waiting {
                                            ui.row()
                                                .size(7.0, 7.0)
                                                .rounded(999.0)
                                                .bg(colors.orange_access)
                                                .offset(24.0, 1.0)
                                                .children(|_| {});
                                        }
                                    });
                                    ui.text(format!("@{}", m.name))
                                        .text_size(11.0)
                                        .when(selected, |t| t.font_medium())
                                        .text_color(if retired {
                                            colors.tertiary
                                        } else {
                                            colors.primary
                                        })
                                        .truncate();
                                });
                            if hit.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if hit.clicked() {
                                next_selected = Some(m.name.clone());
                            }
                        } else {
                            let qmood = BeeMood::from_queen(view.queen.status, view.phase);
                            ui.column()
                                .size(node_w, node_h)
                                .offset(ox, oy)
                                .center()
                                .gap(2.0)
                                .children(|ui| {
                                    pixel_bee::render_opts(
                                        ui,
                                        true,
                                        pixel_bee::queen_color(),
                                        qmood,
                                        if compact { 26.0 } else { 32.0 },
                                        true,
                                        false,
                                    );
                                    ui.text("蜂后")
                                        .text_size(11.0)
                                        .font_medium()
                                        .text_color(colors.primary);
                                });
                        }
                    }
                });
            });

        if let Some(sel) = next_selected {
            state.selected_worker = Some(sel);
        }

        if let Some(member) = state
            .selected_worker
            .as_deref()
            .and_then(|n| view.member(n))
            .or_else(|| view.members.first())
        {
            action = render_inspector(ui, member, view.phase);
        }
    });
    action
}

fn render_inspector(
    ui: &mut Ui<'_>,
    member: &SwarmMember,
    phase: SwarmPhase,
) -> Option<SwarmUiAction> {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let bee_col = pixel_bee::worker_color(member.color_index);
    let mood = BeeMood::from_worker(member.status, phase);
    let retired = member.status == MemberStatus::Retired || phase == SwarmPhase::Ended;
    let mut action = None;

    ui.column()
        .w_fill()
        .rounded(layout.card)
        .border(1, colors.border)
        .bg(colors.surface)
        .p(12.0)
        .gap(8.0)
        .children(|ui| {
            ui.row().w_fill().gap(10.0).items_center().children(|ui| {
                pixel_bee::render_opts(ui, false, bee_col, mood, 34.0, true, false);
                ui.column().fill().gap(2.0).children(|ui| {
                    ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                        ui.text(format!("@{}", member.name))
                            .text_size(13.0)
                            .font_semibold()
                            .text_color(colors.primary);
                        ui.row()
                            .px(5.0)
                            .py(1.0)
                            .rounded(4.0)
                            .bg(colors.code)
                            .children(|ui| {
                                ui.text(member.kind.label())
                                    .text_size(10.5)
                                    .text_color(colors.tertiary);
                            });
                        let st_color = match member.status {
                            MemberStatus::Working if !retired => colors.diff_add,
                            MemberStatus::Waiting if !retired => colors.orange_access,
                            MemberStatus::Blocked if !retired => colors.diff_del,
                            _ => colors.tertiary,
                        };
                        ui.text(if phase == SwarmPhase::Paused && !retired {
                            "已暂停"
                        } else {
                            member.status.label()
                        })
                        .text_size(11.5)
                        .text_color(st_color);
                    });
                    let sub = if !member.current_action.is_empty() {
                        member.current_action.clone()
                    } else if !member.status_detail.is_empty() {
                        member.status_detail.clone()
                    } else {
                        member.title.clone()
                    };
                    ui.text(sub)
                        .text_size(12.0)
                        .text_color(colors.tertiary)
                        .truncate();
                });

                ui.row().gap(4.0).items_center().children(|ui| {
                    if !retired {
                        let (_, reply) = ui
                            .row()
                            .h(25.0)
                            .px(8.0)
                            .rounded(6.0)
                            .items_center()
                            .bg(colors.hover)
                            .hover(|s| s.bg(colors.selected))
                            .children_with_response(|ui| {
                                ui.text("@回复")
                                    .text_size(11.5)
                                    .text_color(colors.secondary)
                                    .no_shrink();
                            });
                        if reply.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if reply.clicked() {
                            action = Some(SwarmUiAction::PrefillMention(member.name.clone()));
                        }
                    }
                    if !member.unlanded_files.is_empty() {
                        if ui.button("落地").small().outline().clicked() {
                            action = Some(SwarmUiAction::Land(member.name.clone()));
                        }
                    }
                });
            });

            if !member.steps.is_empty() {
                ui.row().w_fill().pl(4.0).children(|ui| {
                    ui.canvas(1.0, Sizing::FILL).passive().paint(move |p| {
                        p.rect(Rect::new(0.0, 0.0, 1.0, p.size().1), colors.border);
                    });
                    ui.column().w_fill().pl(8.0).gap(4.0).children(|ui| {
                        for step in member.steps.iter().rev().take(4).rev() {
                            ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                                render_tool_icon(ui, &step.tool, 12.0, colors.tertiary);
                                ui.text(tool_verb(&step.tool, step.running))
                                    .text_size(11.5)
                                    .text_color(if step.is_error {
                                        colors.diff_del
                                    } else {
                                        colors.secondary
                                    })
                                    .no_shrink();
                                ui.text(&step.summary)
                                    .mono()
                                    .text_size(11.0)
                                    .text_color(colors.tertiary)
                                    .truncate()
                                    .w_fill();
                            });
                        }
                    });
                });
            }

            let mut stats = Vec::new();
            if !member.model.is_empty() {
                stats.push(member.model.clone());
            }
            if member.step_count > 0 {
                stats.push(format!("{} 步", member.step_count));
            }
            if member.duration_ms > 0 {
                stats.push(format_duration(member.duration_ms));
            }
            if member.tokens > 0 {
                stats.push(format_tokens(member.tokens));
            }
            if !member.unlanded_files.is_empty() {
                stats.push(format!("{} 个待落地文件", member.unlanded_files.len()));
            }
            if !stats.is_empty() {
                ui.text(stats.join(" · "))
                    .text_size(11.0)
                    .text_color(colors.tertiary);
            }
        });
    action
}
