use cpui::{Context, Key, Offscreen};

use super::{
    attachments::{format_prompt_attachments, split_prompt_attachments},
    error_text::describe_error,
    exchange::group_into_exchanges,
    exchange_tools::restore_tools,
    file_change_collect::exchange_file_changes,
    questionnaire_parse::parse_questionnaire,
    visual_chat::{rich_app, sample_question},
};
use crate::{skin, visual::Preview, visual_fixture::fixture};

#[test]
fn chat_exchange_error_questionnaire_and_attachments_match_react() {
    let app = rich_app();
    let ex = group_into_exchanges(&app.chat);
    assert_eq!((ex.len(), ex[0].intermediate.len()), (2, 1));
    let tools = restore_tools(&app.chat.messages, &app.chat.ui.live_tools);
    let msgs = [&ex[0].intermediate[0], ex[0].final_msg.as_ref().unwrap()];
    assert_eq!(
        exchange_file_changes(&msgs, &tools, &app.cwd)[0].path,
        "src/store/settings.ts"
    );
    let e = describe_error(
        r#"429: {"type":"FreeUsageLimitError","message":"Rate limit. (request id: req_9)"}"#,
    );
    assert_eq!(
        (e.title.as_str(), e.request_id.as_deref()),
        ("已达免费额度上限（429）", Some("req_9"))
    );
    assert!(describe_error("Request aborted by user").aborted);
    let qs = parse_questionnaire(&sample_question().title).unwrap();
    assert!((qs.len() == 2) && qs[0].options[0].recommended && qs[1].multi_select);
    let raw = "文件：\"src/app.rs\"\n\n请帮我重构这个模块";
    let (clean, files) = split_prompt_attachments(raw);
    assert_eq!(
        (
            clean.as_str(),
            files.len(),
            format_prompt_attachments(&clean, &files)
        ),
        ("请帮我重构这个模块", 1, raw.into())
    );
    let mut q_app = fixture(true);
    q_app.chat.requests.push_back(sample_question());
    let (mut pv, mut ctx) = (Preview(q_app), Context::new(skin::theme(true)));
    let mut t = Offscreen::new(1280.0, 820.0, 1.0).unwrap();
    ctx.frame(&mut t, &mut pv);
    for k in [Key::Down, Key::Enter] {
        ctx.input.keys.push(k);
        ctx.frame(&mut t, &mut pv);
        ctx.input.keys.clear();
    }
    assert_eq!(pv.0.chat.ui.questionnaire.index, 1);

    let (mut pv2, mut ctx2) = (Preview(rich_app()), Context::new(skin::theme(true)));
    let mut t2 = Offscreen::new(1280.0, 820.0, 1.0).unwrap();
    for _ in 0..4 {
        ctx2.frame(&mut t2, &mut pv2);
    }
    ctx2.input.pointer = Some((308.0, 364.0));
    for _ in 0..3 {
        ctx2.frame(&mut t2, &mut pv2);
    }
    assert!(pv2.0.chat.ui.rail_hover.is_some());
}
