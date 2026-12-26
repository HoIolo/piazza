use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::Path,
    thread,
};

const ASTRA: &str = "gpt-6.3-astra";

fn wait_for(s: &mut Scene, condition: impl Fn(&mut Scene) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !condition(s) {
        if Instant::now() >= deadline {
            save(&s.target, "discovery-timeout");
            panic!("timeout, worker error: {:?}", s.pane().accounts.rpc.error);
        }
        s.frame();
        thread::sleep(Duration::from_millis(10));
    }
    s.settle();
}

fn click_input(s: &mut Scene, index: usize) {
    let pos = s
        .ctx
        .accessibility()
        .nodes
        .iter()
        .filter_map(|(_, n)| {
            if !matches!(
                n.role(),
                Role::TextInput | Role::PasswordInput | Role::ComboBox | Role::SearchInput
            ) {
                return None;
            }
            let b = n.bounds()?;
            (b.x0 > 700.).then_some((((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32))
        })
        .nth(index)
        .unwrap();
    s.click_pos(pos);
}

fn check(s: &mut Scene, id: &str) {
    let tree = s.ctx.accessibility();
    let b = tree
        .nodes
        .iter()
        .find_map(|(_, n)| {
            if n.role() == Role::CheckBox && n.label() == Some(id) {
                n.bounds()
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("missing checkbox {id}"));
    s.click_pos(((b.x0 + 6.) as f32, ((b.y0 + b.y1) * 0.5) as f32));
}

#[test]
fn refresh_is_independent_of_login_and_local_edits() {
    let mut s = Scene::new(900., 600., true);
    s.app.0.settings.open_models();
    s.pane().preview_providers();
    s.pane().doc = Some(Ok(json!({})));
    let (worker, mut commands) = Worker::recording();
    s.pane().accounts.rpc.worker = Some(worker);
    s.settle();
    s.click("刷新模型");
    let command = commands.try_recv().unwrap();
    assert_eq!(command["type"], "refresh_catalog");
    assert_eq!(command["force"], true);
    let rpc = &mut s.pane().accounts.rpc;
    rpc.prompt = json!({"id":"still-active"});
    rpc.busy = true;
    rpc.receive_catalog(Ok(json!({
        "status":{"bundled":"2026-12-25","updated":"2026-12-26 12:03","failed":0,"offline":false},
        "providers":[{"id":"openai-codex","name":"stale","stored":"api_key","methods":[],"catalog":[
            {"id":"gpt-4"},{"id":ASTRA,"name":"GPT-6.3 Astra"}]}]
    })));
    assert_eq!(rpc.prompt["id"], "still-active");
    assert!(rpc.busy && !rpc.sync.loading && rpc.sync.chat_refresh);
    assert_eq!(rpc.providers[0].name, "OpenAI Codex");
    assert!(rpc.providers[0].stored.is_none());
    assert_eq!(rpc.providers[0].catalog[0].id, ASTRA);
    rpc.receive_catalog(Err("unavailable".into()));
    assert_eq!(rpc.providers[0].catalog[0].id, ASTRA);
    assert!(!s.app.0.settings.take_runtime_change(true));
}

#[test]
fn only_latest_discovery_can_populate_a_drawer() {
    let mut s = Scene::new(1200., 820., false);
    s.app.0.settings.open_models();
    s.pane().preview_providers();
    s.pane().doc = Some(Ok(json!({})));
    s.settle();
    s.click("添加自定义服务商");
    let (worker, mut commands) = Worker::recording();
    let rpc = &mut s.pane().accounts.rpc;
    rpc.worker = Some(worker);
    rpc.discover("openai-responses", "https://first.invalid/v1", "test");
    let first = commands.try_recv().unwrap();
    rpc.clear_discovery();
    assert_eq!(commands.try_recv().unwrap()["type"], "cancel_discovery");
    rpc.discover("openai-completions", "https://second.invalid/v1", "test");
    let second = commands.try_recv().unwrap();
    assert_ne!(first["id"], second["id"]);
    rpc.discovery.receive(
        second["id"].as_str(),
        Ok(json!([{"id":ASTRA},{"id":ASTRA,"headers":{"bad":"secret"}}])),
    );
    rpc.discovery
        .receive(first["id"].as_str(), Ok(json!([{"id":"stale"}])));
    s.settle();
    assert!(s.has(ASTRA));
    assert!(!s.has("stale"));
    check(&mut s, ASTRA);
    assert_eq!(s.pane().accounts.rpc.discovery.count(), 1);
    s.click("取消");
    assert!(!s.app.0.settings.take_runtime_change(true));
    s.click("添加自定义服务商");
    assert!(!s.has(ASTRA));
    assert_eq!(s.pane().accounts.rpc.discovery.count(), 0);
}

fn gateway() -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for stream in listener.incoming().take(2) {
            let mut stream = stream.unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(8)))
                .unwrap();
            let headers = BufReader::new(&stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .collect::<Vec<_>>();
            assert_eq!(headers[0], "GET /v1/models HTTP/1.1");
            assert!(
                headers
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case("authorization: Bearer local-test"))
            );
            let body = json!({"data":[
                {"id":"gpt-4"},{"id":ASTRA,"headers":{"X":"ignore"}},{"id":"gpt-6.2-sol"},
                {"id":"example-reasoner","context_length":256000,"reasoning":true},
                {"id":"example-chat"},{"id":"example-chat"},{"id":"example-pro"},
                {"id":"example-large"},{"id":"example-fast"}
            ]})
            .to_string();
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",body.len(),body).unwrap();
        }
    });
    (base, server)
}

/// Called only inside the isolated setup test after its empty-directory guard.
pub(super) fn bulk_import(dir: &Path, path: &std::path::PathBuf) {
    let (url, server) = gateway();
    let mut s = Scene::new(1200., 820., false);
    s.app.0.settings.open_models();
    wait_for(&mut s, |s| s.pane().accounts.rpc.loaded);
    s.click("添加自定义服务商");
    s.ctx.input.text = url;
    s.settle();
    click_input(&mut s, 1);
    s.ctx.input.text = "local-test".into();
    s.settle();
    click_input(&mut s, 2);
    s.ctx.input.text = "本地网关".into();
    s.settle();
    wait_for(&mut s, |s| s.has(ASTRA));
    save(&s.target, "auto-discovery");
    check(&mut s, ASTRA);
    check(&mut s, "gpt-6.2-sol");
    assert_eq!(s.pane().accounts.rpc.discovery.count(), 2);
    save(&s.target, "auto-selected");
    click_input(&mut s, 4);
    s.ctx.input.text = "example".into();
    s.settle();
    s.click("全选结果");
    s.settle();
    assert_eq!(s.pane().accounts.rpc.discovery.count(), 7);
    save(&s.target, "auto-filter");
    s.click("取消全选");
    s.settle();
    assert_eq!(s.pane().accounts.rpc.discovery.count(), 2);
    assert_eq!(crate::config::read_json(path).unwrap(), json!({}));
    s.click("添加服务商");
    let saved = crate::config::read_json(path).unwrap();
    let models = &saved["providers"]["custom-127-0-0-1"]["models"];
    assert_eq!(models.as_array().unwrap().len(), 2);
    assert_eq!(models[0]["id"], ASTRA);
    assert!(models[0].get("headers").is_none());
    assert_eq!(models[0]["reasoning"], true);
    assert!(s.app.0.settings.take_runtime_change(true));
    s.click("添加模型");
    wait_for(&mut s, |s| s.has(ASTRA));
    assert_eq!(
        s.ctx
            .accessibility()
            .nodes
            .iter()
            .filter(|(_, n)| {
                n.role() == Role::Label
                    && (n.label() == Some("已添加") || n.value() == Some("已添加"))
            })
            .count(),
        2
    );
    save(&s.target, "auto-existing");
    check(&mut s, ASTRA);
    assert_eq!(s.pane().accounts.rpc.discovery.count(), 0);
    check(&mut s, "example-reasoner");
    s.click("保存");
    server.join().unwrap();
    let updated = crate::config::read_json(path).unwrap();
    let models2 = updated["providers"]["custom-127-0-0-1"]["models"]
        .as_array()
        .unwrap();
    assert_eq!(models2.len(), 3);
    assert_eq!(models2[..2], models.as_array().unwrap()[..]);
    assert_eq!(models2[2]["contextWindow"], 256000);
    save(&s.target, "auto-configured");
    s.click("返回应用");
    let chat = &mut s.app.0.chat;
    chat.connect(dir.display().to_string(), None, cpui::Waker::new(|| {}));
    let end = Instant::now() + Duration::from_secs(15);
    while !chat.connected || chat.loading_history || chat.models.len() < 3 {
        chat.poll();
        assert!(chat.error.is_none(), "{:?}", chat.error);
        assert!(Instant::now() < end, "chat did not see the imported models");
        thread::sleep(Duration::from_millis(20));
    }
    for id in [ASTRA, "gpt-6.2-sol", "example-reasoner"] {
        assert!(
            chat.models
                .iter()
                .any(|(_, m)| m.provider == "custom-127-0-0-1" && m.id == id)
        );
    }
    assert!(s.window_actions.is_empty());
}
