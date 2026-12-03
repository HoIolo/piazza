use cpui::{App, Context, Offscreen, Ui};

use super::HistoryWindow;
use crate::{chat::Chat, protocol::Message, skin, timeline};

#[test]
fn scrolling_prepends_twenty_rows_without_moving_the_reading_position() {
    #[derive(Default)]
    struct Thread {
        history: HistoryWindow,
        offset: f32,
        active: usize,
    }

    impl App for Thread {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let start = self.history.start(65);
            let mut rows = Vec::new();
            let (_, scroll) = ui
                .scroll()
                .stick_to_bottom()
                .w(960.0)
                .h(600.0)
                .children_with_response(|ui| {
                    for index in start..65 {
                        ui.key(index, |ui| {
                            let (_, row) = ui.row().w_fill().h(50.0).children_with_response(|ui| {
                                ui.text(format!("第 {index} 轮"));
                            });
                            rows.push(row.rect());
                        });
                    }
                });
            self.active = self.history.update(ui, &scroll, start, &rows);
            self.offset = ui
                .scroll_metrics(&scroll)
                .map_or(0.0, |(offset, _, _)| offset);
        }
    }

    let mut thread = Thread::default();
    let mut ctx = Context::new(skin::theme(true));
    let mut target = Offscreen::new(960.0, 600.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut thread);
    assert_eq!(thread.history.start(65), 45);
    assert_eq!(thread.offset, 400.0);

    ctx.input.pointer = Some((500.0, 300.0));
    ctx.input.scroll = -300.0;
    ctx.frame(&mut target, &mut thread);
    ctx.frame(&mut target, &mut thread);
    assert_eq!(thread.history.start(65), 25);
    assert_eq!(thread.offset, 1100.0);
    assert_eq!(thread.active, 47);
}

#[test]
fn oldest_rail_tick_opens_history_outside_the_initial_window() {
    struct Thread(Chat);

    impl App for Thread {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            timeline::ui_in_stage(&mut self.0, ui, 760.0, 960.0);
        }
    }

    let mut app = Thread(Chat::default());
    for index in 0..65 {
        for role in ["user", "assistant"] {
            app.0.messages.push(Message {
                role: role.into(),
                text: format!("{role} message {index}"),
                ..Message::default()
            });
        }
    }
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(true)
    });
    let mut target = Offscreen::new(960.0, 620.0, 1.0).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    assert_eq!(app.0.ui.history.start(65), 45);

    ctx.input.pointer = Some((28.0, 51.0));
    ctx.frame(&mut target, &mut app);
    assert_eq!(app.0.ui.rail_hover, Some(0));

    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.frame(&mut target, &mut app);
    ctx.input.down = false;
    ctx.input.released = true;
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    assert_eq!(app.0.ui.history.start(65), 0);
    assert!(app.0.ui.history.jump.is_none());
    assert_eq!(app.0.ui.history.reading_offset, Some(0.0));
}
