use std::time::{Duration, Instant};

use cpui::{Context, Key, Offscreen, accesskit::Role};
use serde_json::json;

use super::ModelsPane;
use crate::{
    settings::visual::{button_center, save},
    skin,
    visual::Preview,
    visual_fixture::fixture,
    worker::Worker,
};

#[path = "model_discovery_tests.rs"]
mod discovery_tests;
#[path = "provider_interaction_tests.rs"]
mod provider_interaction;

struct Scene {
    app: Preview,
    ctx: Context,
    target: Offscreen,
    now: Instant,
    window_actions: Vec<&'static str>,
}

impl Scene {
    fn new(width: f32, height: f32, dark: bool) -> Self {
        let mut app = Preview(fixture(false));
        app.0.settings.cwd.clone_from(&app.0.cwd);
        Self {
            app,
            ctx: Context::new(skin::theme(dark)),
            target: Offscreen::new(width, height, 1.0).unwrap(),
            now: Instant::now(),
            window_actions: Vec::new(),
        }
    }

    fn pane(&mut self) -> &mut ModelsPane {
        &mut self.app.0.settings.panes.models
    }

    fn frame(&mut self) {
        self.now += Duration::from_millis(65);
        self.ctx.input.time = Some(self.now);
        let out = self.ctx.frame(&mut self.target, &mut self.app);
        for (emitted, action) in [
            (out.close_window || out.quit, "close"),
            (out.drag_window, "drag"),
            (out.minimize_window, "minimize"),
            (out.toggle_maximize_window, "maximize"),
        ] {
            if emitted {
                self.window_actions.push(action);
            }
        }
    }

    fn settle(&mut self) {
        self.ctx.input.pointer = None;
        for _ in 0..6 {
            self.frame();
        }
    }

    fn click(&mut self, name: &str) {
        let pos = button_center(&mut self.ctx, name);
        self.click_pos(pos);
    }

    // The picker repeats the current model in a popover above its trigger.
    fn click_top_text(&mut self, text: &str) {
        let tree = self.ctx.accessibility();
        let b = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.value() == Some(text) || n.label() == Some(text))
            .filter_map(|(_, n)| n.bounds())
            .min_by(|a, b| a.y0.total_cmp(&b.y0))
            .unwrap_or_else(|| panic!("missing {text}"));
        self.click_pos((((b.x0 + b.x1) / 2.) as f32, ((b.y0 + b.y1) / 2.) as f32));
    }

    fn click_pos(&mut self, pos: (f32, f32)) {
        self.tap(pos);
        self.settle();
    }

    fn tap(&mut self, pos: (f32, f32)) {
        self.ctx.input.pointer = Some(pos);
        self.frame();
        self.ctx.input.down = true;
        self.ctx.input.pressed = true;
        self.frame();
        self.ctx.input.down = false;
        self.ctx.input.pressed = false;
        self.ctx.input.released = true;
        self.frame();
        self.ctx.input.released = false;
    }

    fn has(&mut self, name: &str) -> bool {
        self.ctx
            .accessibility()
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some(name))
    }

    fn last_button(&mut self, name: &str) -> (f32, f32) {
        let tree = self.ctx.accessibility();
        let b = tree
            .nodes
            .iter()
            .rev()
            .find(|(_, n)| n.role() == Role::Button && n.label() == Some(name))
            .unwrap_or_else(|| panic!("missing button {name}"))
            .1
            .bounds()
            .unwrap();
        (((b.x0 + b.x1) / 2.) as f32, ((b.y0 + b.y1) / 2.) as f32)
    }
}

#[test]
fn brand_icons_keep_the_provider_rows_clickable() {
    for (suffix, dark, scale) in [("light", false, 1.), ("dark", true, 1.25)] {
        let mut s = Scene::new(1200., 820., dark);
        s.target = Offscreen::new(1200., 820., scale).unwrap();
        s.app.0.settings.open_models();
        s.pane().preview_providers();
        s.pane().doc = Some(Ok(json!({"providers": {
            "magpie": {"api":"openai-completions", "baseUrl":"https://example.invalid",
                "models":[{"id":"deepseek-flash","name":"DeepSeek Flash","reasoning":true}]},
            "gateway": {"name":"Local Gateway","api":"openai-completions","baseUrl":"http://localhost:8080",
                "models":[{"id":"grok-4.7","reasoning":true}]}
        }})));
        s.settle();
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            save(&s.target, &format!("model-logos-{suffix}"));
        }
        let (_, y) = button_center(&mut s.ctx, "查看 OpenAI Codex 模型");
        // The first column is shared by provider marks and model marks.
        let left = s
            .ctx
            .accessibility()
            .nodes
            .iter()
            .find(|(_, n)| n.role() == Role::Button && n.label() == Some("查看 OpenAI Codex 模型"))
            .and_then(|(_, node)| node.bounds())
            .unwrap()
            .x0 as f32;
        s.click_pos((left + skin::layout().nav_indent, y));
        assert!(
            s.ctx
                .accessibility()
                .nodes
                .iter()
                .any(|(_, n)| n.label() == Some("gpt-5-mini") || n.value() == Some("gpt-5-mini"))
        );
        assert!(s.window_actions.is_empty());
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            save(&s.target, &format!("model-logos-catalog-{suffix}"));
        }
    }
}

#[test]
#[cfg(not(target_os = "macos"))]
fn editor_owns_the_caption_area_until_dismissed() {
    let mut s = Scene::new(1200., 820., false);
    s.app.0.settings.open_models();
    s.pane().preview_providers();
    let doc = json!({"providers": {"local": {
        "api": "openai-completions", "baseUrl": "http://localhost:8080/v1",
        "models": [{"id": "demo"}]
    }}});
    s.pane().doc = Some(Ok(doc.clone()));
    s.settle();
    // Real caption hit positions from the 1200 x 820 desktop window.
    let close = (1177., 23.);
    s.click("添加自定义服务商");
    assert!(s.ctx.accessibility().nodes.iter().any(|(_, n)| {
        n.role() == Role::Dialog && n.label() == Some("添加自定义服务商")
    }));
    s.click_pos(close);
    assert!(s.window_actions.is_empty(), "{:?}", s.window_actions);
    assert!(s.has("关闭抽屉"));
    s.click_pos((1131., 23.));
    s.click_pos((1085., 23.));
    assert!(s.window_actions.is_empty(), "{:?}", s.window_actions);
    let dismiss = button_center(&mut s.ctx, "关闭抽屉");
    assert!(dismiss.1 > crate::skin::layout().titlebar);
    s.tap(dismiss);
    // A quick repeat while the sheet is sliding off must not hit the caption.
    s.click_pos(close);
    assert!(s.window_actions.is_empty(), "{:?}", s.window_actions);
    for action in ["编辑服务商", "添加模型", "编辑模型"] {
        s.click(action);
        s.click("关闭抽屉");
        assert!(!s.has("关闭抽屉"));
        assert!(s.app.0.settings.open);
        assert!(s.window_actions.is_empty(), "{:?}", s.window_actions);
    }
    s.click("添加自定义服务商");
    s.ctx.input.keys.push(Key::Escape);
    s.settle();
    assert!(!s.has("关闭抽屉"));
    assert!(s.app.0.settings.open);
    s.click("编辑模型");
    s.click_pos((450., 180.));
    assert!(!s.has("关闭抽屉"));
    assert!(s.app.0.settings.open);
    assert!(!s.app.0.settings.take_runtime_change(true));
    assert_eq!(s.pane().doc.as_ref().unwrap().as_ref().unwrap(), &doc);
    // Verify this test can actually catch window commands after the sheet has gone.
    s.click_pos((1085., 23.));
    s.click_pos((1131., 23.));
    s.click_pos(close);
    assert_eq!(s.window_actions, ["minimize", "maximize", "close"]);
}

#[test]
fn narrow_screen_search_confirmation_and_account_escape() {
    let mut s = Scene::new(900., 600., true);
    s.app.0.settings.open_models();
    s.pane().preview_providers();
    s.pane().doc = Some(Ok(json!({"providers": {"local": {
        "api":"openai-completions", "baseUrl":"http://localhost:8080/v1", "apiKey":"secret-search",
        "models":[{"id":"first"},{"id":"second","name":"Test display"}]
    }}})));
    let (worker, mut calls) = Worker::recording();
    s.pane().accounts.rpc.worker = Some(worker);
    s.settle();
    s.click("账号登录");
    assert!(!s.has("查看 Google 模型"));
    assert!(s.has("查看 OpenAI Codex 模型"));
    s.click("API Key");
    assert!(s.has("查看 Google 模型"));
    assert!(!s.has("查看 OpenAI Codex 模型"));
    s.click("全部");
    s.click("收起模型列表");
    assert!(!s.has("编辑模型"));
    s.pane().query = "DISPLAY".into();
    s.settle();
    s.click("编辑模型");
    let (x, y) = button_center(&mut s.ctx, "保存");
    assert!(x < 900. && y < 600.);
    s.click("关闭抽屉");
    assert!(s.window_actions.is_empty());
    s.click("删除模型");
    assert_eq!(s.pane().removal.as_ref().unwrap().1, Some(1));
    assert!(s.has("确认删除"));
    s.click("取消");
    assert!(!s.app.0.settings.take_runtime_change(true));
    s.pane().query = "secret-search".into();
    s.settle();
    assert!(!s.has("编辑服务商"));
    s.pane().query = "gemini-pro".into();
    s.settle();
    assert!(s.has("查看 Google 模型"));
    assert!(!s.has("查看 Anthropic 模型"));
    s.click("查看 Google 模型");
    assert!(
        s.ctx
            .accessibility()
            .nodes
            .iter()
            .any(|(_, n)| n.role() == Role::Label
                && (n.label() == Some("Gemini Pro") || n.value() == Some("Gemini Pro")))
    );
    let pos = s.last_button("API Key");
    s.click_pos(pos);
    let login = calls.try_recv().unwrap();
    assert_eq!(login["provider"], "google");
    assert_eq!(login["method"], "api_key");
    s.pane().accounts.rpc.prompt =
        json!({"id":"secret", "prompt":{"message":"API Key","type":"secret"}});
    s.settle();
    assert!(s.has("显示密码"));
    s.ctx.input.keys.push(Key::Escape);
    s.settle();
    assert!(s.app.0.settings.open);
    assert_eq!(calls.try_recv().unwrap()["type"], "account_cancel");
    assert!(calls.try_recv().is_err());
    assert!(!s.has("取消授权"));
}

#[test]
#[ignore = "uses isolated PIAZZA_DATA_DIR, staged Pi and PIAZZA_NATIVE_PREVIEW"]
fn native_model_setup_flow() {
    let dir = crate::data_dir::data_root().unwrap();
    assert!(dir.starts_with(std::env::temp_dir()));
    assert!(
        dir.components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with("PiazzaLayout-"))
    );
    let path = crate::config::models_path().unwrap();
    assert!(path.starts_with(&dir));
    assert!(!path.exists() && !path.with_file_name("auth.json").exists());
    let mut s = Scene::new(1200., 820., false);
    s.app.0.chat.model = None;
    s.app.0.chat.models.clear();
    s.app.0.chat.model_choice = None;
    s.settle();
    s.click("配置模型");
    assert!(s.app.0.settings.open);
    let deadline = Instant::now() + Duration::from_secs(20);
    while !s.pane().accounts.rpc.loaded && Instant::now() < deadline {
        assert!(
            s.pane().accounts.rpc.error.is_none(),
            "{:?}",
            s.pane().accounts.rpc.error
        );
        s.frame();
    }
    assert!(s.pane().accounts.rpc.loaded);
    s.settle();
    for key in ["openai", "openai-codex"] {
        let p = s
            .pane()
            .accounts
            .rpc
            .providers
            .iter()
            .find(|p| p.id == key)
            .unwrap();
        assert_eq!(p.catalog[0].id, "gpt-6.3-astra");
    }
    save(&s.target, "real-directory");
    provider_interaction::check_live_directory(&mut s);
    let (_, deepseek_y) = button_center(&mut s.ctx, "查看 DeepSeek 模型");
    let (key_x, _) = s.last_button("API Key");
    s.click_pos((key_x, deepseek_y));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !s.has("显示密码") && Instant::now() < deadline {
        s.frame();
    }
    assert!(s.has("显示密码"));
    s.settle();
    save(&s.target, "real-account");
    s.click("取消授权");
    assert!(!s.has("取消授权"));
    assert!(s.pane().accounts.rpc.error.is_none());
    s.click("添加自定义服务商");
    let dismiss = button_center(&mut s.ctx, "关闭抽屉");
    s.ctx.input.pointer = Some(dismiss);
    for _ in 0..5 {
        s.frame();
    }
    save(&s.target, "real-close-hover");
    s.click_pos(dismiss);
    assert!(s.window_actions.is_empty() && s.app.0.settings.open);
    assert!(!path.exists());
    s.click("添加自定义服务商");
    s.ctx.input.text = "https://gateway.example.invalid/v1".into();
    s.settle();
    save(&s.target, "real-create");
    let inputs = s
        .ctx
        .accessibility()
        .nodes
        .iter()
        .filter_map(|(_, n)| {
            if !matches!(
                n.role(),
                Role::TextInput | Role::PasswordInput | Role::ComboBox
            ) {
                return None;
            }
            let b = n.bounds()?;
            (b.x0 > 700.).then_some((((b.x0 + b.x1) / 2.) as f32, ((b.y0 + b.y1) / 2.) as f32))
        })
        .collect::<Vec<_>>();
    assert_eq!(inputs.len(), 5, "{inputs:?}");
    for (idx, value) in [(1, "demo-only"), (2, "示例网关"), (4, "demo-model")] {
        s.click_pos(inputs[idx]);
        s.ctx.input.text = value.into();
        s.frame();
    }
    s.settle();
    save(&s.target, "real-filled");
    s.click("添加服务商");
    save(&s.target, "real-saved");
    assert!(!s.app.0.settings.take_runtime_change(false));
    assert!(s.app.0.settings.take_runtime_change(true));
    let doc = crate::config::read_json(&path).unwrap();
    assert_eq!(
        doc["providers"]["custom-gateway-example-invalid"]["models"][0]["id"],
        "demo-model"
    );
    s.click("添加模型");
    s.ctx.input.text = "demo-model".into();
    s.settle();
    s.click("保存");
    assert!(s.has("取消"));
    save(&s.target, "real-duplicate");
    assert!(!s.app.0.settings.take_runtime_change(true));
    s.click("取消");
    assert!(!s.has("取消"));
    s.click("删除服务商");
    assert!(s.has("确认删除"));
    s.click("取消");
    assert_eq!(doc, crate::config::read_json(&path).unwrap());
    s.settle();
    s.click("编辑服务商");
    s.click("请求头与会话");
    s.click("开启");
    s.click("添加会话 ID");
    s.click("保存");
    assert!(s.app.0.settings.take_runtime_change(true));
    let saved = crate::config::read_json(&path).unwrap();
    let gateway = &saved["providers"]["custom-gateway-example-invalid"];
    assert_eq!(gateway["compat"]["sendSessionAffinityHeaders"], true);
    assert_eq!(gateway["headers"]["X-Session-Id"], "{{sessionId}}");
    save(&s.target, "real-configured");
    assert!(!s.has("查看 示例网关 模型"));
    s.click("返回应用");
    assert!(!s.app.0.settings.open);
    assert!(s.pane().accounts.rpc.worker.is_none());
    let chat = &mut s.app.0.chat;
    chat.connect(dir.display().to_string(), None, cpui::Waker::new(|| {}));
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        chat.poll();
        assert!(chat.error.is_none(), "{:?}", chat.error);
        if chat.connected
            && chat.model.is_some()
            && !chat.loading_history
            && chat.models.iter().any(|(_, m)| {
                m.id == "demo-model" && m.provider == "custom-gateway-example-invalid"
            })
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "saved model was not listed by the chat worker"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    s.settle();
    save(&s.target, "real-chat");
    s.click_top_text("demo-model");
    s.click_top_text("demo-model");
    save(&s.target, "real-picker");
    s.click_top_text("管理模型与账号");
    assert!(s.app.0.settings.open);
    s.click("删除模型");
    s.click("确认删除");
    assert!(s.app.0.settings.take_runtime_change(true));
    let remaining = crate::config::read_json(&path).unwrap();
    let cfg = &remaining["providers"]["custom-gateway-example-invalid"];
    assert_eq!(cfg["models"], json!([]));
    assert_eq!(cfg["name"], "示例网关");
    assert!(!s.has("编辑模型"));
    drop(s);
    crate::config::write_json(&path, &json!({})).unwrap();
    discovery_tests::bulk_import(&dir, &path);
}
