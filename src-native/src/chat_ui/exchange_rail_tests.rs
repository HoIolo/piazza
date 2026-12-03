use cpui::{App, Context, Offscreen, Rect, Ui};

use super::{
    exchange::{Exchange, group_into_exchanges},
    exchange_rail, exchange_rail_preview,
    state::UiState,
    types::Message,
};
use crate::{chat::Chat, skin};

const LONG_ANSWER: &str = "你好！我是运行在 pi 里的编码助手，主要能帮你做这些事：\
    **代码与文件** - 读/写/改文件，批量精确编辑 \
    - 在项目里跑命令（构建、测试、git、脚本） \
    - 排查报错、读懂陌生代码库、重构成更清晰的结构 \
    **工程任务** - 从零搭建功能与端到端验证";

struct RailHarness {
    state: UiState,
    exchanges: Vec<Exchange>,
    last_jump: Option<usize>,
    clamped: Vec<String>,
}

impl App for RailHarness {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let colors = skin::palette(ui.theme().is_dark());
        self.clamped = exchange_rail_preview::clamp_lines(ui, LONG_ANSWER, 278.0, 13.0, 3);
        let stage = Rect::new(0.0, 0.0, 960.0, 480.0);
        ui.column()
            .w(stage.w)
            .h(stage.h)
            .bg(colors.canvas)
            .p(80.0)
            .children(|ui| {
                ui.text("• 在项目里跑命令（构建、测试、git、脚本）")
                    .text_size(14.0)
                    .text_color(colors.primary);
                ui.text(LONG_ANSWER)
                    .text_size(14.0)
                    .text_color(colors.secondary);
            });
        if let Some(j) = exchange_rail::render(ui, &mut self.state, &self.exchanges, stage, 1) {
            self.last_jump = Some(j);
        }
    }
}

#[test]
fn rail_preview_clamps_to_three_lines_and_stays_open_on_card_hover() {
    let msgs = vec![
        Message {
            role: "user".into(),
            text: "你好呀，你目前可以做什么呢".into(),
            ..Message::default()
        },
        Message {
            role: "assistant".into(),
            text: LONG_ANSWER.into(),
            ..Message::default()
        },
        Message {
            role: "user".into(),
            text: "第二轮提问".into(),
            ..Message::default()
        },
        Message {
            role: "assistant".into(),
            text: "第二轮回复".into(),
            ..Message::default()
        },
    ];
    let mut chat = Chat::default();
    chat.messages = msgs;
    let mut app = RailHarness {
        state: UiState::default(),
        exchanges: group_into_exchanges(&chat),
        last_jump: None,
        clamped: Vec::new(),
    };
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(960.0, 480.0, 1.0).unwrap();
    for _ in 0..2 {
        ctx.frame(&mut target, &mut app);
    }
    assert_eq!(app.clamped.len(), 3);
    assert!(app.clamped[2].ends_with('…'));

    // 1. Hover tick 0 (rail starts at x=24, y≈221)
    ctx.input.pointer = Some((36.0, 234.0));
    ctx.frame(&mut target, &mut app);
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.state.rail_hover, Some(0));
    let card = app.state.rail_preview_rect.expect("preview card rect");

    // 2. Move across the horizontal gap bridge between rail and card -> stays open
    ctx.input.pointer = Some((card.x - 4.0, 234.0));
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.state.rail_hover, Some(0));

    // 3. Move onto the preview card itself -> stays open, capture light preview
    ctx.input.pointer = Some((card.x + 80.0, card.y + 40.0));
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.state.rail_hover, Some(0));
    if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
        let f = target.snapshot();
        let _ = crate::visual::write_preview(
            &std::path::Path::new(&dir).join("light-rail-preview.ppm"),
            f.width,
            f.height,
            &f.pixels,
        );
    }

    // 4. Clicking the preview card jumps to exchange 0
    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.frame(&mut target, &mut app);
    ctx.input.down = false;
    ctx.input.pressed = false;
    ctx.input.released = true;
    ctx.frame(&mut target, &mut app);
    ctx.input.released = false;
    assert_eq!(app.last_jump, Some(0));

    // 5. Moving far away closes the preview
    ctx.input.pointer = Some((700.0, 50.0));
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.state.rail_hover, None);
}
