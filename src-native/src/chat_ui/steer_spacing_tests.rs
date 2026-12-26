use std::collections::HashMap;

use cpui::{App, Context, Offscreen, Ui};

use super::{
    UiState,
    exchange::{Exchange, history},
    exchange_tools::restore_tools,
    exchange_view,
    types::{Message, MessageSegment, ToolExec},
};
use crate::skin;

struct Row {
    exchange: Exchange,
    tools: HashMap<String, ToolExec>,
    state: UiState,
    active: bool,
    height: f32,
}

impl App for Row {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.state.begin_frame();
        let (_, rect) = ui.measured_row(0, self.active, |ui| {
            exchange_view::render(
                ui,
                &mut self.state,
                &self.exchange,
                0,
                true,
                &self.tools,
                None,
                None,
                false,
                "",
                self.active,
                false,
                false,
                true,
                false,
                None,
                None,
                640.0,
            );
        });
        self.height = rect.h;
    }
}

fn height(messages: &[Message], active: bool) -> f32 {
    let mut row = Row {
        exchange: history(messages).pop().unwrap(),
        tools: restore_tools(messages, &HashMap::new()),
        state: UiState::default(),
        active,
        height: 0.0,
    };
    row.state.expanded_exchanges.insert(0);
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(640.0, 480.0, 1.0).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut row);
    }
    assert!(row.height > 0.0);
    row.height
}

#[test]
fn steers_own_one_gap_after_output_and_keep_it_when_the_next_reply_arrives() {
    let tool = Message {
        role: "assistant".into(),
        segments: vec![MessageSegment {
            kind: "toolCall".into(),
            id: "t1".into(),
            name: "bash".into(),
            command_arg: Some("date".into()),
            ..Default::default()
        }],
        timestamp: Some(1),
        ..Default::default()
    };
    let steer = Message {
        role: "user".into(),
        text: "p155这里".into(),
        steered: true,
        timestamp: Some(2),
        ..Default::default()
    };
    let reply = Message {
        role: "assistant".into(),
        text: "已调整".into(),
        timestamp: Some(3),
        ..Default::default()
    };
    for active in [true, false] {
        let base = height(std::slice::from_ref(&tool), active);
        let one = height(&[tool.clone(), steer.clone()], active);
        let two = height(&[tool.clone(), steer.clone(), steer.clone()], active);
        let extra = two - one;
        let gap = skin::layout().message_gap;
        assert!(extra > gap);
        assert_eq!(one - base, extra + gap);
        let after_text = height(&[reply.clone(), steer.clone()], active);
        assert_eq!(
            after_text - height(std::slice::from_ref(&reply), active),
            extra + gap
        );
        let middle = height(&[tool.clone(), steer.clone(), reply.clone()], active);
        assert_eq!(
            middle - height(&[tool.clone(), reply.clone()], active),
            extra
        );
    }
}
