use std::{
    env,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use cpui::Waker;

use crate::{chat::Chat, config};

#[test]
#[ignore = "requires the local Pi RPC smoke fixture"]
fn opens_full_history_streams_and_reopens() {
    let workspace = env::var("PIAZZA_NATIVE_SMOKE_CWD").expect("isolated fixture workspace");
    let session = env::var("PIAZZA_NATIVE_SMOKE_SESSION").expect("isolated fixture session");
    assert!(PathBuf::from(&session).starts_with(crate::data_dir::sessions_dir().unwrap()));
    let fixture = config::read_json(&config::models_path().unwrap()).unwrap();
    assert!(
        fixture["providers"]["native-fixture"]["baseUrl"]
            .as_str()
            .is_some_and(|address| address.starts_with("http://127.0.0.1:"))
    );
    let waker = Waker::new(|| {});
    let mut chat = Chat::default();
    chat.connect(workspace.clone(), Some(session.clone()), waker.clone());
    wait_for(&mut chat, |chat| {
        chat.connected && chat.model.is_some() && !chat.loading_history
    });
    assert!(contains(&chat, "saved-answer-59"));

    assert!(contains(&chat, "saved-answer-00"));
    assert_eq!(
        crate::chat_ui::exchange::group_into_exchanges(&chat).len(),
        60
    );

    chat.draft = "CPUI 原生会话测试".into();
    chat.submit();
    wait_for(&mut chat, |chat| chat.stream.contains("Piazza "));
    assert!(chat.busy());
    wait_for(&mut chat, |chat| {
        !chat.busy() && contains(chat, "CPUI 流式验证通过")
    });
    assert!(contains(&chat, "CPUI 原生会话测试"));

    chat.connect(workspace, Some(session), waker);
    wait_for(&mut chat, |chat| {
        chat.connected && contains(chat, "CPUI 流式验证通过")
    });
    assert!(contains(&chat, "CPUI 原生会话测试"));

    let mut side = Chat::side();
    side.connect(
        env::var("PIAZZA_NATIVE_SMOKE_CWD").unwrap(),
        None,
        Waker::new(|| {}),
    );
    wait_for(&mut side, |chat| {
        chat.connected && chat.model.is_some() && !chat.loading_history
    });
    assert_eq!(side.session_file, None);
    let path = chat.session_file.as_ref().unwrap();
    assert!(side.send(serde_json::json!({"type": "seed_from_session", "id": "seed_from_session", "sessionPath": path})));
    wait_for(&mut side, |chat| contains(chat, "CPUI 原生会话测试"));
    assert_eq!(side.session_file, None);
}

fn contains(chat: &Chat, text: &str) -> bool {
    chat.messages
        .iter()
        .any(|message| message.text.contains(text))
}

fn wait_for(chat: &mut Chat, condition: impl Fn(&Chat) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(18);
    loop {
        chat.poll();
        assert!(chat.error.is_none(), "Pi reported {:?}", chat.error);
        if condition(chat) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "Pi did not reach the expected state"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn context_window_persists_settings_and_uses_pi_sync_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let models_path = dir.path().join("models.json");
    let init_s = serde_json::json!({ "theme": "dark", "compaction": { "keepRecentTokens": 8000 } });
    let init_m = serde_json::json!({
        "providers": { "deepseek": { "models": [{ "id": "deepseek-chat", "contextWindow": 200_000 }] } }
    });
    std::fs::write(&settings_path, init_s.to_string()).unwrap();
    std::fs::write(&models_path, init_m.to_string()).unwrap();
    crate::context_window::persist_to_paths(
        &settings_path,
        &models_path,
        "deepseek",
        "deepseek-chat",
        500_000,
        true,
        true,
    )
    .unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&settings_path).unwrap()).unwrap();
    let models: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&models_path).unwrap()).unwrap();
    assert_eq!(saved["theme"], "dark");
    assert_eq!(saved["compaction"]["enabled"], true);
    assert_eq!(saved["compaction"]["keepRecentTokens"], 8000);
    assert_eq!(saved["compaction"]["reserveTokens"], 100_000);
    assert_eq!(
        saved["compaction"]["modelOverrides"]["deepseek/deepseek-chat"]["reserveTokens"],
        100_000
    );
    assert_eq!(
        saved["modelContextWindows"]["deepseek/deepseek-chat"],
        500_000
    );
    assert_eq!(
        models["providers"]["deepseek"]["models"][0]["contextWindow"],
        500_000
    );
    assert_eq!(
        crate::context_window::resolve_windows(&saved, &models).get("deepseek/deepseek-chat"),
        Some(&500_000)
    );
    let cmd = crate::context_window::sync_command();
    assert_eq!(cmd["type"], "prompt");
    assert_eq!(cmd["message"], "/piazza-sync-context-window");
}

#[test]
fn live_context_usage_updates_during_multi_step_turn_and_compaction() {
    let mut chat = crate::chat::Chat::default();
    chat.model = Some(crate::protocol::Model {
        provider: "magpie".into(),
        id: "deepseek-flash".into(),
        name: "DeepSeek Flash".into(),
        context_window: 500_000,
    });
    // Initial empty session reports 0 tokens before turn starts.
    let init_stats = r#"{"type":"response","command":"get_session_stats","success":true,"data":{"contextUsage":{"tokens":0,"contextWindow":500000}}}"#;
    chat.handle(crate::protocol::parse(init_stats).unwrap());
    assert_eq!(chat.context_usage, Some((0, 500_000)));

    // Turn begins and an intermediate toolUse round completes with real usage.
    chat.handle(crate::protocol::Event::AgentStart);
    let round1 = r#"{"type":"message_end","message":{"role":"assistant","stopReason":"toolUse","content":[{"type":"toolCall","id":"t1","name":"bash","arguments":{"command":"ls"}}],"usage":{"input":5998,"output":2051,"cacheRead":117248,"cacheWrite":0,"totalTokens":125297}}}"#;
    chat.handle(crate::protocol::parse(round1).unwrap());
    assert_eq!(chat.context_usage, Some((125_297, 500_000)));

    // A stale 0-token stats reply arriving while busy must not clobber live usage.
    chat.handle(crate::protocol::parse(init_stats).unwrap());
    assert_eq!(chat.context_usage, Some((125_297, 500_000)));

    // An aborted assistant message must not clobber valid live usage either.
    let aborted = r#"{"type":"message_end","message":{"role":"assistant","stopReason":"aborted","content":[],"usage":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0,"totalTokens":0}}}"#;
    chat.handle(crate::protocol::parse(aborted).unwrap());
    assert_eq!(chat.context_usage, Some((125_297, 500_000)));

    // Mid-turn compaction clears stale pre-compaction count, then next round sets post-compaction usage.
    chat.handle(crate::protocol::Event::CompactionEnd(None));
    assert_eq!(chat.context_usage, None);
    let round2 = r#"{"type":"message_end","message":{"role":"assistant","stopReason":"stop","content":[{"type":"text","text":"done"}],"usage":{"input":1200,"output":300,"cacheRead":18500,"cacheWrite":0,"totalTokens":20000}}}"#;
    chat.handle(crate::protocol::parse(round2).unwrap());
    assert_eq!(chat.context_usage, Some((20_000, 500_000)));
}

#[test]
fn middle_topbar_drags_on_blank_and_long_title_while_preserving_double_click_rename() {
    use cpui::{Context, Offscreen};
    use std::time::{Duration, Instant};

    let mut app = crate::visual::Preview(crate::visual_fixture::fixture(false));
    app.0.chat.session_file = Some("demo.jsonl".into());
    app.0.chat.session_name = Some(
        "我目前在这个会话里没有磁盘访问工具，没法直接扫描你的 D 盘和 E 盘，所以不能继续处理长标题测试".into(),
    );
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..crate::skin::theme(false)
    });
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    let t0 = Instant::now();
    for i in 0..3 {
        ctx.input.time = Some(t0 + Duration::from_millis(i * 16));
        ctx.frame(&mut target, &mut app);
    }

    // 1. Pressing near the top/middle blank margin of the center topbar initiates drag immediately.
    let mid_x = app.0.sidebar.width + 200.0;
    ctx.input.pointer = Some((mid_x, 8.0));
    ctx.input.time = Some(t0 + Duration::from_millis(60));
    ctx.frame(&mut target, &mut app);
    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.input.time = Some(t0 + Duration::from_millis(76));
    let out = ctx.frame(&mut target, &mut app);
    assert!(
        out.drag_window,
        "pressing empty space in middle topbar must trigger drag_window"
    );
    ctx.input.down = false;
    ctx.input.pressed = false;
    ctx.input.released = true;
    ctx.input.time = Some(t0 + Duration::from_millis(92));
    ctx.frame(&mut target, &mut app);
    ctx.input.released = false;

    // 2. Pressing & dragging >= 3px directly on the long session title triggers drag_window.
    let title_x = app.0.sidebar.width + 160.0;
    let title_y = 23.0;
    ctx.input.pointer = Some((title_x, title_y));
    ctx.input.time = Some(t0 + Duration::from_millis(200));
    ctx.frame(&mut target, &mut app);
    ctx.input.down = true;
    ctx.input.pressed = true;
    ctx.input.time = Some(t0 + Duration::from_millis(216));
    let out_press = ctx.frame(&mut target, &mut app);
    assert!(!out_press.drag_window, "stationary press on title waits for drag threshold");
    ctx.input.pressed = false;
    ctx.input.pointer = Some((title_x + 8.0, title_y + 2.0));
    ctx.input.time = Some(t0 + Duration::from_millis(232));
    let out_drag = ctx.frame(&mut target, &mut app);
    assert!(
        out_drag.drag_window,
        "dragging directly on the long session title must trigger drag_window"
    );
    ctx.input.down = false;
    ctx.input.released = true;
    ctx.input.time = Some(t0 + Duration::from_millis(248));
    ctx.frame(&mut target, &mut app);
    ctx.input.released = false;

    // 3. Stationary double-click on the title still enters inline rename mode.
    ctx.input.pointer = Some((title_x, title_y));
    ctx.input.time = Some(t0 + Duration::from_millis(900));
    ctx.frame(&mut target, &mut app);
    for click in 0..2 {
        let base = 920 + click * 100;
        ctx.input.down = true;
        ctx.input.pressed = true;
        ctx.input.time = Some(t0 + Duration::from_millis(base));
        ctx.frame(&mut target, &mut app);
        ctx.input.pressed = false;
        ctx.input.down = false;
        ctx.input.released = true;
        ctx.input.time = Some(t0 + Duration::from_millis(base + 20));
        ctx.frame(&mut target, &mut app);
        ctx.input.released = false;
    }
    assert!(
        app.0.renaming,
        "double-clicking the session title must still enter inline rename mode"
    );
}
