use cpui::{App, Context, Key, Offscreen, Ui};

use super::{state::UiState, tool_block, tool_group, types::ToolExec};
use crate::skin;

#[test]
fn wheel_scrolls_the_conversation_over_fitting_cards_and_at_a_nested_boundary() {
    #[derive(Default)]
    struct Pane {
        offset: f32,
        nested: f32,
    }

    impl App for Pane {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let (_, main) = ui.scroll().w(320.0).h(240.0).children_with_response(|ui| {
                ui.scroll().w_fill().max_h(144.0).children(|ui| {
                    ui.row().h(36.0).w_fill().children(|ui| {
                        ui.button("审核");
                    });
                });
                let (_, nested) = ui.scroll().w_fill().h(80.0).children_with_response(|ui| {
                    ui.column().h(180.0).children(|ui| {
                        ui.text("工具详情");
                    });
                });
                self.nested = ui.scroll_metrics(&nested).map_or(0.0, |m| m.0);
                ui.column().h(500.0).children(|ui| {
                    ui.text("后续消息");
                });
            });
            self.offset = ui.scroll_metrics(&main).map_or(0.0, |m| m.0);
        }
    }

    let mut pane = Pane::default();
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(480.0, 300.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut pane);
    let wheel = |ctx: &mut Context, target: &mut Offscreen, pane: &mut Pane, y, delta| {
        ctx.input.pointer = Some((20.0, y));
        ctx.input.scroll = delta;
        ctx.frame(target, pane);
    };
    wheel(&mut ctx, &mut target, &mut pane, 15.0, 18.0);
    assert_eq!(pane.offset, 18.0);
    wheel(&mut ctx, &mut target, &mut pane, 50.0, 400.0);
    assert_eq!((pane.nested, pane.offset), (100.0, 18.0));
    wheel(&mut ctx, &mut target, &mut pane, 50.0, 20.0);
    assert_eq!((pane.nested, pane.offset), (100.0, 38.0));
    wheel(&mut ctx, &mut target, &mut pane, 30.0, -140.0);
    assert_eq!((pane.nested, pane.offset), (0.0, 38.0));
    wheel(&mut ctx, &mut target, &mut pane, 30.0, -20.0);
    assert_eq!((pane.nested, pane.offset), (0.0, 18.0));
}

#[test]
fn tool_group_and_single_details_accept_keyboard_and_pointer_activation() {
    struct Tools {
        state: UiState,
        entries: [ToolExec; 2],
    }

    impl App for Tools {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.state.begin_frame();
            ui.column().w(420.0).children(|ui| {
                tool_group::render(
                    ui,
                    &mut self.state,
                    "test",
                    &[&self.entries[0], &self.entries[1]],
                    None,
                );
                tool_block::render(ui, &mut self.state, &self.entries[1]);
            });
        }
    }

    let mut tools = Tools {
        state: UiState::default(),
        entries: [
            ToolExec {
                id: "tool-first".into(),
                name: "read".into(),
                summary: "LICENSE".into(),
                running: true,
                ..ToolExec::default()
            },
            ToolExec {
                id: "tool-second".into(),
                name: "bash".into(),
                summary: "node --version".into(),
                command_arg: Some("node --version".into()),
                output: "v26".into(),
                ..ToolExec::default()
            },
        ],
    };
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(true)
    });
    let mut target = Offscreen::new(480.0, 400.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut tools);
    ctx.input.keys.push(Key::Tab);
    ctx.frame(&mut target, &mut tools);
    ctx.input.keys.push(Key::Enter);
    ctx.frame(&mut target, &mut tools);
    assert!(tools.state.expanded_groups.contains("test"));

    ctx.input.pointer = Some((30.0, 61.0));
    ctx.frame(&mut target, &mut tools);
    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.frame(&mut target, &mut tools);
    ctx.input.down = false;
    ctx.input.released = true;
    ctx.frame(&mut target, &mut tools);
    assert!(tools.state.expanded_tools.contains("tool-second"));
}
