use super::super::ProviderDialog;
use super::*;

const COMMAND: &str = "https://api.commandcode.ai/provider/v1";

#[test]
fn provider_edits_roundtrip_headers_and_only_change_the_selected_compat_flag() {
    let mut cfg = json!({
        "models":[{"id":"demo", "headers":{"X-Model":"custom"}}],
        "compat":{"supportsDeveloperRole": false, "sendSessionAffinityHeaders":true},
        "headers":{"X-Key":"$TEST_KEY","X-Handwritten":"!unchanged", "X-Session":"{{sessionId}}"},
        "other": "keep"
    });
    let mut draft = HeaderDraft::read(&cfg);
    let original = cfg.clone();
    assert_eq!(draft.affinity, Some(true));
    draft.apply(cfg.as_object_mut().unwrap()).unwrap();
    assert_eq!(original, cfg);
    draft.affinity = Some(false);
    draft.apply(cfg.as_object_mut().unwrap()).unwrap();
    assert_eq!(cfg["compat"][AFFINITY], false);
    draft.affinity = None;
    draft.rows[0].removing = true;
    draft.apply(cfg.as_object_mut().unwrap()).unwrap();
    assert_eq!(cfg["compat"], json!({"supportsDeveloperRole":false}));
    assert_eq!(cfg["models"], original["models"]);
    assert_eq!(cfg["other"], "keep");
    assert_eq!(
        cfg["headers"],
        json!({"X-Handwritten":"!unchanged","X-Session":"{{sessionId}}"})
    );
}

#[test]
fn commandcode_and_other_providers_support_custom_names_and_full_removal() {
    assert_eq!(session_header_name(COMMAND), "CommandCode-Session-Id");
    assert_eq!(
        session_header_name("https://api.commandcode.ai.example.org"),
        "X-Session-Id"
    );
    let mut cfg = json!({});
    let mut draft = HeaderDraft::default();
    draft.affinity = Some(true);
    draft.add(session_header_name(COMMAND), SESSION);
    draft.add("X-Note", "$!literal");
    draft.apply(cfg.as_object_mut().unwrap()).unwrap();
    assert_eq!(cfg["headers"]["CommandCode-Session-Id"], SESSION);
    assert_eq!(cfg["headers"]["X-Note"], "$!literal");
    assert_eq!(cfg["compat"][AFFINITY], true);
    draft.rows.clear();
    draft.affinity = None;
    draft.apply(cfg.as_object_mut().unwrap()).unwrap();
    assert_eq!(cfg, json!({}));
}

#[test]
fn invalid_headers_never_disclose_values_or_remove_the_original_provider() {
    let original = json!({"providers":{"test":{"api":"openai-completions", "baseUrl":COMMAND,
        "headers":{"X-Test":"secret"}}}});
    for (name, value) in [
        ("x-test", "secret"),
        ("X-Other", "secret\r\nInjected: content"),
        ("X-Other", "!secret"),
        ("X-Bad\n", "secret"),
        ("X:Bad", "secret"),
        ("", "secret"),
    ] {
        let mut doc = original.clone();
        let mut draft = ProviderDialog {
            key: "renamed".into(),
            original_key: Some("test".into()),
            base_url: COMMAND.into(),
            api: "openai-completions".into(),
            headers: HeaderDraft::read(&doc["providers"]["test"]),
            ..Default::default()
        };
        draft.headers.add(name, value);
        let error = draft.apply(&mut doc).unwrap_err();
        assert!(!error.contains("secret"));
        assert_eq!(doc, original);
    }
}
