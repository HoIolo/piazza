use cpui::{CursorIcon, IconName, Rect, Sizing, Ui};

use super::{
    chrome,
    portraits::{self, AgentRole},
};
use crate::skin;

struct Starter {
    icon: IconName,
    title: &'static str,
    summary: &'static str,
    prompt: &'static str,
}

const STARTERS: [Starter; 4] = [
    Starter {
        icon: IconName::Compass,
        title: "梳理项目结构",
        summary: "拆解模块边界与核心数据流，输出清晰架构报告",
        prompt: "请并行调研当前项目的核心模块结构、主流程数据流以及主要耦合点，输出一份结构化的架构梳理与改进建议。",
    },
    Starter {
        icon: IconName::Bug,
        title: "排查并修复问题",
        summary: "定位根因并在隔离副本验证补丁与回归测试",
        prompt: "请先只读排查近期改动或核心路径中的潜在缺陷与边界异常，再在独立副本中修复高优先级问题并补充回归测试，汇总补丁供我审阅。",
    },
    Starter {
        icon: IconName::Diagram,
        title: "跨模块功能开发",
        summary: "拆分多路子任务并行实现，完成后统一审阅落地",
        prompt: "我需要实现一个跨模块的新功能：先帮我调研现有实现与接口约束，拆分为可并行的清晰子任务计划，实现完成后汇总补丁供我审阅。",
    },
    Starter {
        icon: IconName::Refresh,
        title: "代码审查与补测",
        summary: "全面排查边界风险，并在隔离副本补充单元测试",
        prompt: "请全面审阅当前工作区核心逻辑的健壮性与错误处理，整理审查意见，并在独立副本中为关键路径补齐单元测试。",
    },
];

pub fn render(ui: &mut Ui<'_>, cwd: &str, width: f32) -> Option<String> {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let deck_w = width.min(680.0).max(320.0);
    let project = chrome::workspace_name(cwd);
    let mut picked = None;

    ui.column()
        .w(deck_w)
        .h_fill()
        .items_center()
        .justify_center()
        .gap(22.0)
        .children(|ui| {
            // Clean centered header harmonized with Piazza Developer Chat
            ui.column().w_fill().items_center().gap(10.0).children(|ui| {
                ui.row().rounded(28.0).shadow_sm().children(|ui| {
                    portraits::circle(ui, AgentRole::Commander, 54.0);
                });
                ui.row()
                    .justify_center()
                    .items_center()
                    .gap(6.0)
                    .children(|ui| {
                        ui.title("要在").font_normal();
                        ui.column().gap(1.0).children(|ui| {
                            ui.title(&project).font_normal().truncate();
                            ui.canvas(Sizing::FILL, 1.5).paint(|p| {
                                p.rect(
                                    Rect::new(0.0, 0.0, p.size().0, 1.2),
                                    colors.primary,
                                );
                            });
                        });
                        ui.title("并行完成什么？").font_normal();
                    });
                ui.text("可一次交代多件事，后台隔离并行执行，只在需要你拍板或交付时提醒")
                    .text_size(13.0)
                    .text_color(colors.secondary)
                    .text_align(cpui::Align::Center)
                    .w_fill();
            });

            // Clean 2x2 starter grid (minimal icon + title + 1-line summary)
            let gap = layout.medium;
            let two_col = deck_w >= 480.0;
            let card_w = if two_col {
                ((deck_w - gap) * 0.5).floor()
            } else {
                deck_w
            };
            let accent_colors = skin::suggestion_colors();
            let card_bg = if dark {
                colors.agent_panel
            } else {
                colors.surface
            };

            ui.column().w(deck_w).gap(gap).children(|ui| {
                for (row_idx, pair) in STARTERS.chunks(if two_col { 2 } else { 1 }).enumerate() {
                    ui.row().w(deck_w).gap(gap).children(|ui| {
                        for (col_idx, item) in pair.iter().enumerate() {
                            let idx = row_idx * 2 + col_idx;
                            let icon_col = accent_colors[idx % accent_colors.len()];
                            let (_, card) = ui
                                .column()
                                .w(card_w)
                                .p(15.0)
                                .gap(6.0)
                                .rounded(layout.card)
                                .bg(card_bg)
                                .border(1, colors.border)
                                .shadow_sm()
                                .hover(|s| {
                                    s.bg(colors.hover)
                                        .border(1, colors.border_strong)
                                })
                                .children_with_response(|ui| {
                                    ui.row().w_fill().items_center().gap(8.0).children(|ui| {
                                        ui.icon(item.icon)
                                            .size(17)
                                            .text_color(icon_col)
                                            .passive();
                                        ui.text(item.title)
                                            .text_size(13.5)
                                            .font_medium()
                                            .text_color(colors.primary)
                                            .w_fill();
                                    });
                                    ui.text(item.summary)
                                        .text_size(12.0)
                                        .text_color(colors.secondary)
                                        .w_fill();
                                });
                            if card.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if card.clicked() {
                                picked = Some(item.prompt.to_owned());
                            }
                        }
                    });
                }
            });
        });

    picked
}
