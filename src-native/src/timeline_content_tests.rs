use super::TimelineContent;
use crate::{
    chat::Chat,
    chat_ui::{exchange::group_into_exchanges, types::Message},
    protocol::Event,
};

fn message(role: &str, text: &str) -> Message {
    Message {
        role: role.into(),
        text: text.into(),
        ..Default::default()
    }
}

fn check(chat: &mut Chat) {
    TimelineContent::sync(chat);
    let expected = group_into_exchanges(chat);
    let actual = &chat.timeline_content.as_ref().unwrap().exchanges;
    assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
}

#[test]
fn resume_then_submit_keeps_indices_and_refreshes_same_length_text() {
    let mut chat = Chat::default();
    chat.messages = vec![
        message("assistant", "welcome"),
        message("user", "first"),
        message("assistant", "answer"),
        message("user", "next"),
    ];
    check(&mut chat);
    chat.generating = true;
    chat.ui.start_turn();
    chat.handle(Event::Text("abc".into()));
    check(&mut chat);
    chat.handle(Event::AssistantStart);
    chat.handle(Event::Text("xyz".into()));
    check(&mut chat);
    chat.ui.finish_turn(false);
    chat.stream.clear();
    chat.prompt = Some("new".into());
    chat.ui.start_turn();
    check(&mut chat);
    chat.handle(Event::UserEnd(message("user", "new")));
    chat.handle(Event::AssistantEnd(message("assistant", "live")));
    check(&mut chat);
    chat.handle(Event::ThinkingStart);
    chat.handle(Event::Thinking("thinking".into()));
    check(&mut chat);
    chat.handle(Event::ThinkingEnd);
    check(&mut chat);
}

#[test]
fn layout_passes_reuse_live_messages_and_updates_keep_history() {
    let mut chat = Chat::default();
    chat.messages = vec![message("user", "history"), message("assistant", "answer")];
    chat.prompt = Some("live".into());
    chat.handle(Event::Text("first".into()));
    check(&mut chat);
    let marker = |chat: &Chat, index: usize| {
        chat.timeline_content.as_ref().unwrap().exchanges[index]
            .changes
            .get()
            .is_some()
    };
    for ex in &chat.timeline_content.as_ref().unwrap().exchanges {
        ex.changes.get_or_init(Vec::new);
    }
    TimelineContent::sync(&mut chat);
    assert!(marker(&chat, 0) && marker(&chat, 1));
    chat.handle(Event::Text(" second".into()));
    TimelineContent::sync(&mut chat);
    assert!(marker(&chat, 0) && !marker(&chat, 1));
}

#[test]
fn variable_height_rows_reappear_in_the_same_frame_after_jumps() {
    use cpui::{App, Context, Offscreen, Ui};
    #[derive(Default)]
    struct Rows {
        built: Vec<usize>,
        extent: f32,
        revision: u32,
    }
    impl App for Rows {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.built.clear();
            let (_, scroll) = ui.scroll().w(320.).h(200.).children_with_response(|ui| {
                for i in 0..50 {
                    ui.key(i, |ui| {
                        ui.measured_row(self.revision, false, |ui| {
                            self.built.push(i);
                            ui.row()
                                .w_fill()
                                .h(30. + (i % 2) as f32 * 10. + self.revision as f32);
                        });
                    });
                }
            });
            self.extent = ui.scroll_metrics(&scroll).map_or(0., |m| m.2);
        }
    }
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.,
        ..crate::skin::theme(false)
    });
    let mut target = Offscreen::new(320., 200., 1.).unwrap();
    let mut rows = Rows::default();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut rows);
    }
    assert!(rows.built.len() < 15 && rows.built.contains(&0));
    assert_eq!(rows.extent, 1750.);
    ctx.input.pointer = Some((100., 100.));
    ctx.input.scroll = 2000.;
    ctx.frame(&mut target, &mut rows);
    assert!(rows.built.contains(&49) && !rows.built.contains(&0));
    assert_eq!(rows.extent, 1750.);
    rows.revision = 1;
    ctx.frame(&mut target, &mut rows);
    assert_eq!(rows.extent, 1800.);
    ctx.input.scroll = -2000.;
    ctx.frame(&mut target, &mut rows);
    assert!(rows.built.contains(&0));
}
