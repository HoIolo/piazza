use super::{Workbench, composer, service::Action, tasks};
use crate::{
    markdown, orchestration::live_reply::ReplyTarget, protocol::Model, skin, timeline_blocks,
};
use cpui::{IconName, Ui};

pub fn agent_chat(
    state: &mut Workbench,
    ui: &mut Ui<'_>,
    model: Option<&Model>,
    width: f32,
) -> Option<Action> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let busy = state.incoming.is_some();
    let mut action = None;
    let empty = state.snapshot.turns.is_empty() && state.snapshot.runs.is_empty();
    ui.column()
        .w(width)
        .h_fill()
        .gap(layout.small)
        .children(|ui| {
            if empty {
                ui.column().fill().center().gap(12.0).children(|ui| {
                    ui.row()
                        .w(52.0)
                        .h(52.0)
                        .center()
                        .rounded(26.0)
                        .bg(colors.agent_panel)
                        .border(1, colors.border)
                        .children(|ui| {
                            ui.icon(IconName::Sparkle)
                                .size(24)
                                .text_color(colors.agent_accent);
                        });
                    ui.title("任务编排 · Super Agent").font_normal();
                    ui.text("把复杂需求拆解成并行子任务，审批后自动执行并汇总补丁。")
                        .text_color(colors.secondary);
                });
            } else {
                ui.scroll()
                    .stick_to_bottom()
                    .fill()
                    .pt(layout.large)
                    .pb(layout.gutter)
                    .gap(layout.gutter)
                    .children(|ui| {
                        let mut pick_prompt = None;
                        for turn in state.snapshot.turns.iter().rev() {
                            ui.key(turn.id, |ui| {
                                if let Some(p) = render_turn(&state.snapshot.live, turn, ui, width)
                                {
                                    pick_prompt = Some(p);
                                }
                            });
                        }
                        if let Some(p) = pick_prompt {
                            state.draft = p;
                        }
                        for run in &state.snapshot.runs {
                            if let Some(a) = tasks::ui(run, ui, busy, &mut state.target) {
                                action = Some(a);
                            }
                        }
                    });
            }
            if let Some(error) = &state.error {
                timeline_blocks::error_banner(ui, error);
            }
            if let Some(a) =
                composer::composer_box(state, ui, model, busy, "描述目标，交由任务编排规划执行…")
            {
                action = Some(a);
            }
        });
    action
}

fn render_turn(
    live: &[crate::orchestration::live_reply::LiveReply],
    turn: &crate::orchestration::chat_store::Turn,
    ui: &mut Ui<'_>,
    width: f32,
) -> Option<String> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut picked = None;
    ui.row().w_fill().justify_end().children(|ui| {
        ui.column()
            .max_w(width * 0.72)
            .px(layout.gutter)
            .py(10.0)
            .rounded(layout.bubble)
            .bg(colors.agent_panel)
            .border(1, colors.border)
            .children(|ui| {
                ui.text(&turn.message).selectable();
            });
    });
    if let Some(error) = &turn.error {
        timeline_blocks::error_banner(ui, error);
    }
    if let Some(reply) = &turn.reply {
        markdown::ui(ui, reply);
    } else if let Some(frame) = live
        .iter()
        .find(|f| matches!(f.target, ReplyTarget::Reply { turn_id } if turn_id == turn.id))
    {
        markdown::ui(ui, &frame.text);
    } else if turn.state == "planning" {
        ui.row().gap(6.0).children(|ui| {
            ui.spinner();
            ui.text("正在拟定计划…").text_sm().muted();
        });
    }
    if !turn.suggestions.is_empty() {
        ui.flow().w_fill().gap(6.0).children(|ui| {
            for s in &turn.suggestions {
                if ui.button(&s.label).outline().small().clicked() {
                    picked = Some(s.prompt.clone());
                }
            }
        });
    }
    if let Some(delivery) = &turn.delivery {
        markdown::ui(ui, &delivery.reply);
    }
    picked
}
