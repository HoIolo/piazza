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
