use std::time::{Duration, Instant};

use super::{error_text::describe_error, exchange};
use crate::{
    context_window::Policy,
    protocol::{Message, Model},
    skin,
    visual::Preview,
    visual_fixture::fixture,
};
use cpui::{Context, Offscreen, accesskit::Role};

const TIMEOUT: &str = "Request timed out.: Connect Timeout Error (attempted addresses: 192.0.2.17:443, [2001:db8::1]:443, timeout: 10000ms) (UND_ERR_CONNECT_TIMEOUT)";

fn failure(t: u64) -> Message {
    Message {
        role: "assistant".into(),
        stop_reason: Some("error".into()),
        error_message: Some(TIMEOUT.into()),
        timestamp: Some(t),
        ..Default::default()
    }
}

fn failed_turn() -> Vec<Message> {
    let mut messages = vec![Message {
        role: "user".into(),
        text: "帮我整理一下这份开发记录。".into(),
        timestamp: Some(1_764_585_600_000),
        ..Default::default()
    }];
    for i in 1..=4 {
        messages.push(failure(1_764_585_600_000 + i * 15_000));
    }
    messages
}

#[test]
fn retries_collapse_without_altering_history_or_hiding_partial_replies() {
    let mut messages = failed_turn();
    let ex = exchange::history(&messages);
    assert_eq!(ex.len(), 1);
    assert!(ex[0].intermediate.is_empty());
    assert_eq!(ex[0].final_msg.as_ref().unwrap().repeated_errors, 3);
    assert_eq!(ex[0].duration_ms, Some(60_000));
    assert!(messages.iter().all(|m| m.repeated_errors == 0));
    let mut partial = failure(1_764_585_700_000);
    partial.text = "部分回复".into();
    messages.push(partial);
    messages.push(failure(1_764_585_710_000));
    let mut auth = failure(1_764_585_720_000);
    auth.error_message = Some("401: Unauthorized".into());
    messages.push(auth);
    messages.extend(failed_turn());
    let ex = exchange::history(&messages);
    assert_eq!(ex.len(), 2);
    assert_eq!(ex[0].intermediate.len(), 3);
    assert_eq!(ex[0].intermediate[1].text, "部分回复");
    assert_eq!(ex[0].final_msg.as_ref().unwrap().repeated_errors, 0);
    assert_eq!(ex[1].final_msg.as_ref().unwrap().repeated_errors, 3);
    assert!(
        describe_error(TIMEOUT)
            .title
            .starts_with("Request timed out.")
    );
    assert_eq!(describe_error(TIMEOUT).detail, Some(TIMEOUT));
    assert_eq!(
        describe_error("Request aborted by user").title,
        "Request aborted by user"
    );
}

fn app() -> Preview {
    let mut app = fixture(true);
    let model = Model {
        provider: "openai".into(),
        id: "gpt-6.2-sol".into(),
        name: "GPT-6.2 Sol".into(),
        context_window: 272_000,
    };
    app.chat.model = Some(model.clone());
    app.chat.model_choice = Some(model.clone());
    app.chat.models = vec![(Some(model.clone()), model.clone())];
    app.chat.context_policy = Some(Policy {
        provider: model.provider,
        model_id: model.id,
        context_window: 272_000,
        enabled: true,
        reserve_tokens: 100_000,
    });
    app.chat.context_usage = Some((298_755, 500_000));
    app.chat.messages = failed_turn();
    app.title = "模型连接测试".into();
    Preview(app)
}

fn label_count(ctx: &Context, text: &str) -> usize {
    ctx.accessibility()
        .nodes
        .iter()
        .filter(|(_, n)| n.label() == Some(text) || n.value() == Some(text))
        .count()
}

#[test]
fn length_turn_uses_inline_error_after_history_reload() {
    use crate::protocol::Event;
    let mut preview = app();
    let chat = &mut preview.0.chat;
    chat.messages.truncate(1);
    let msg = Message {
        role: "assistant".into(),
        timestamp: Some(1764585615000),
        stop_reason: Some("length".into()),
        ..Default::default()
    };
    assert_eq!(
        super::assistant::failure_text(&msg).as_deref(),
        Some("stopReason: length")
    );
    let raw = "Context overflow recovery failed: Summarization failed: This content was flagged for possible cybersecurity risk.";
    super::rpc_actions::apply_stream_event(chat, Event::AssistantEnd(msg.clone()));
    super::rpc_actions::apply_stream_event(chat, Event::CompactionEnd(Some(raw.into())));
    assert!(chat.error.is_none());
    chat.ui.live_rounds.clear();
    chat.messages.push(msg);
    let mut target = Offscreen::new(1200., 820., 1.).unwrap();
    let mut ctx = Context::new(skin::theme(false));
    for _ in 0..10 {
        ctx.frame(&mut target, &mut preview);
    }
    assert!(ctx.accessibility().nodes.iter().any(|(_, n)| {
        n.label()
            .is_some_and(|l| l.contains("Context overflow recovery failed:"))
    }));
    assert_eq!(label_count(&ctx, raw), 0);
    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        crate::settings::visual::save(&target, "inline-length");
    }
}

#[test]
fn timeout_disclosure_opens_and_closes_in_conversation() {
    for (dark, scale) in [(false, 1.0), (true, 1.25)] {
        let mut preview = app();
        let mut target = Offscreen::new(1200., 820., scale).unwrap();
        let mut ctx = Context::new(skin::theme(dark));
        let mut time = Instant::now();
        let mut settle = |ctx: &mut Context, target: &mut Offscreen, pv: &mut Preview| {
            for _ in 0..10 {
                time += Duration::from_millis(50);
                ctx.input.time = Some(time);
                ctx.frame(target, pv);
            }
        };
        settle(&mut ctx, &mut target, &mut preview);
        for (label, name) in [("展开错误详情", "closed"), ("收起错误详情", "open")] {
            if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
                let theme = if dark { "dark" } else { "light" };
                crate::settings::visual::save(&target, &format!("error-{theme}-{name}"));
            }
            let tree = ctx.accessibility();
            let headers = tree
                .nodes
                .iter()
                .filter(|(_, n)| {
                    n.role() == Role::Button
                        && n.label().is_some_and(|s| s.contains("Request timed out."))
                })
                .collect::<Vec<_>>();
            assert_eq!(headers.len(), 1);
            let head = &headers[0].1;
            assert!(head.label().unwrap().contains("已尝试 4 次"));
            assert!(head.label().unwrap().contains(label));
            assert_eq!(head.is_expanded(), Some(name == "open"));
            assert_eq!(label_count(&ctx, TIMEOUT), usize::from(name == "open"));
            let b = head.bounds().unwrap();
            ctx.input.pointer = Some((((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32));
            ctx.frame(&mut target, &mut preview);
            ctx.input.down = true;
            ctx.input.pressed = true;
            ctx.frame(&mut target, &mut preview);
            ctx.input.down = false;
            ctx.input.released = true;
            ctx.frame(&mut target, &mut preview);
            settle(&mut ctx, &mut target, &mut preview);
        }
        assert_eq!(label_count(&ctx, TIMEOUT), 0);
        assert!(preview.0.chat.ui.expanded_errors.is_empty());
        assert_eq!(preview.0.chat.messages.len(), 5);
    }
}

#[test]
fn details_and_window_survive_stale_usage() {
    let mut preview = app();
    let chat = &mut preview.0.chat;
    assert_eq!(chat.current_context_window(), Some(272_000));
    assert_eq!(
        chat.active_context_policy().unwrap().threshold(),
        Some(172_000)
    );
    chat.context_policy.as_mut().unwrap().model_id = "previous".into();
    assert!(chat.active_context_policy().is_none());
    assert_eq!(chat.current_context_window(), Some(272_000));
    chat.context_policy.as_mut().unwrap().model_id = "gpt-6.2-sol".into();
    let mut target = Offscreen::new(1200., 820., 1.).unwrap();
    let mut ctx = Context::new(skin::theme(false));
    let time = Instant::now();
    for step in 0..28 {
        ctx.input.time = Some(time + Duration::from_millis(step * 50));
        if step == 10 {
            ctx.input.pointer = Some((1005., 773.));
        }
        (ctx.input.down, ctx.input.pressed, ctx.input.released) =
            (step == 11, step == 11, step == 12);
        ctx.frame(&mut target, &mut preview);
    }
    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        crate::settings::visual::save(&target, "context-over");
    }
    assert_eq!(label_count(&ctx, "上下文 272k"), 1);
    assert_eq!(label_count(&ctx, "超过 172k 自动压缩"), 1);
    assert_eq!(label_count(&ctx, "已用 299k，发送前将先压缩"), 1);
}
