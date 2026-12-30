use super::*;
use crate::settings::accounts_rpc::CatalogModel;

const CODEX: &str = "查看 OpenAI Codex 模型";

#[test]
fn provider_headers_are_editable_and_masked_in_the_drawer() {
    let mut s = Scene::new(1200., 820., false);
    s.app.0.settings.open_models();
    s.pane().preview_providers();
    let doc = json!({"providers":{"opengo":{
        "api":"openai-completions","baseUrl":"https://api.commandcode.ai/provider/v1",
        "models":[{"id":"demo"}],"headers":{"X-Custom":"private-value"},
        "compat":{"sendSessionAffinityHeaders":true}
    }}});
    s.pane().doc = Some(Ok(doc.clone()));
    s.settle();
    s.click("编辑服务商");
    assert!(!s.has("添加请求头"));
    s.click("请求头与会话");
    s.click("跟随默认");
    s.click("添加会话 ID");
    let tree = s.ctx.accessibility();
    assert!(
        tree.nodes
            .iter()
            .any(|(_, n)| n.value() == Some("CommandCode-Session-Id"))
    );
    assert!(
        !tree
            .nodes
            .iter()
            .any(|(_, n)| n.value() == Some("private-value"))
    );
    assert_eq!(
        tree.nodes
            .iter()
            .filter(|(_, n)| n.label() == Some("删除请求头"))
            .count(),
        2
    );
    if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
        save(&s.target, "provider-headers");
    }
    s.click("删除请求头");
    s.click("添加请求头");
    s.click("取消");
    assert_eq!(s.pane().doc.as_ref().unwrap().as_ref().unwrap(), &doc);
    s.click("添加自定义服务商");
    s.click("请求头与会话");
    s.click("开启");
    assert!(!s.has("删除请求头"));
    s.click("取消");
    assert!(!s.app.0.settings.take_runtime_change(true));
}

fn sample_providers() -> serde_json::Value {
    let mut doc = json!({"providers": {}});
    for i in 1..=3 {
        doc["providers"][format!("example-{i}")] = json!({
            "api":"openai-completions", "baseUrl":"https://example.invalid/v1",
            "name": format!("示例服务商 {i}"), "models":[{"id": format!("example-model-{i}")}]
        });
    }
    doc
}

fn scroll(s: &mut Scene, delta: f32) {
    scroll_at(s, (460., 410.), delta);
}

fn scroll_at(s: &mut Scene, pos: (f32, f32), delta: f32) {
    s.ctx.input.pointer = Some(pos);
    s.ctx.input.scroll = delta;
    s.frame();
    s.ctx.input.scroll = 0.;
    s.settle();
}

#[test]
fn long_catalog_scrolls_inside_the_expanded_provider() {
    let mut s = scrolled_page(true);
    let provider = s
        .pane()
        .accounts
        .rpc
        .providers
        .iter_mut()
        .find(|p| p.id == "openai-codex")
        .unwrap();
    provider.catalog.extend((3..=14).map(|n| CatalogModel {
        id: format!("example-{n}"),
        name: format!("Example {n}"),
    }));
    s.settle();
    let (_, y) = button_center(&mut s.ctx, CODEX);
    s.click_pos((840., y));
    let next = button_center(&mut s.ctx, "查看 openai 模型").1;
    assert!(next > y + 200.);
    scroll_at(&mut s, (480., y + 85.), 260.);
    assert_eq!(button_center(&mut s.ctx, CODEX).1, y);
    assert!(
        s.ctx.accessibility().nodes.iter().any(|(_, n)| {
            n.role() == Role::Label
                && (n.label() == Some("example-14") || n.value() == Some("example-14"))
                && n.bounds()
                    .is_some_and(|b| b.y0 > y as f64 && b.y1 < next as f64)
        }),
        "the last ID should be in view inside the catalog"
    );
    assert!(s.window_actions.is_empty());
}

fn scrolled_page(dark: bool) -> Scene {
    let mut s = Scene::new(1200., 820., dark);
    s.app.0.settings.open_models();
    s.pane().preview_providers();
    s.pane().doc = Some(Ok(sample_providers()));
    for id in ["openai", "deepseek", "github-copilot"] {
        s.pane().accounts.rpc.providers.push(
            serde_json::from_value(json!({
                "id":id, "name":id,"methods":[{"type":"api_key","label":"API Key"}],
                "catalog":[{"id":"demo","name":"Sample"}]
            }))
            .unwrap(),
        );
    }
    s.settle();
    let before = s.target.snapshot().pixels.clone();
    scroll(&mut s, 296.);
    let after = s.target.snapshot();
    for y in 0..skin::layout().titlebar as usize {
        let region = y * 1200 + 1030..(y + 1) * 1200;
        assert!(
            before[region.clone()] == after.pixels[region],
            "content under caption at y={y}"
        );
    }
    s
}

fn detail_visible(s: &mut Scene) -> bool {
    s.ctx.accessibility().nodes.iter().any(|(_, n)| {
        n.role() == Role::Label
            && (n.label() == Some("gpt-5-mini") || n.value() == Some("gpt-5-mini"))
    })
}

#[test]
fn hover_spans_the_row_and_the_fixed_title_remains_draggable() {
    let mut s = scrolled_page(false);
    let (_, y) = button_center(&mut s.ctx, CODEX);
    let resting = s.target.snapshot().pixels.clone();
    s.ctx.input.pointer = Some((348., y - 10.));
    for _ in 0..6 {
        s.frame();
    }
    let hovered = s.target.snapshot();
    let index = |x: usize, dy: f32| (y + dy) as usize * hovered.width as usize + x;
    // Sample the left gutter, empty middle and padding below the login button.
    // A background on just the inner text button would miss both edges.
    let center = index(830, 0.);
    for pos in [index(259, 0.), center, index(1070, 22.)] {
        assert_ne!(resting[pos], hovered.pixels[pos]);
        assert_eq!(hovered.pixels[pos], hovered.pixels[center]);
    }
    let neighbor = index(830, 64.);
    assert_eq!(resting[neighbor], hovered.pixels[neighbor]);
    s.click_pos((270., skin::layout().titlebar * 0.5));
    assert_eq!(s.window_actions, ["drag"]);
}

#[test]
fn scrolled_row_opens_catalog_and_login_stays_independent() {
    let mut s = scrolled_page(false);
    let (worker, mut calls) = Worker::recording();
    s.pane().accounts.rpc.worker = Some(worker);
    let (_, y) = button_center(&mut s.ctx, CODEX);
    let next = "查看 openai 模型";
    let (_, before) = button_center(&mut s.ctx, next);
    assert!((300.0..550.0).contains(&y), "provider at {y}");
    assert!(!detail_visible(&mut s));
    s.click_pos((348., y - 10.));
    let (_, after) = button_center(&mut s.ctx, next);
    assert!(
        after > before + 35.,
        "catalog did not grow: {before} -> {after}"
    );
    assert!(
        detail_visible(&mut s),
        "expected the second model ID, not the summary"
    );
    assert!(calls.try_recv().is_err());
    assert!(
        s.ctx
            .accessibility()
            .nodes
            .iter()
            .any(|(_, n)| n.label() == Some(CODEX) && n.is_expanded() == Some(true))
    );
    s.click_pos((281., y));
    assert!(!detail_visible(&mut s));
    assert_eq!(button_center(&mut s.ctx, next).1, before);
    s.click_pos((414., y - 10.));
    assert!(detail_visible(&mut s));
    s.click_pos((1077., y));
    assert_eq!(calls.try_recv().unwrap()["provider"], "openai-codex");
    assert!(s.has("取消授权"));
    assert!(s.window_actions.is_empty());
}

/// Capture the reported scroll position with the shipped model catalog and
/// synthetic local gateways. Keep the on-disk configuration untouched.
pub(super) fn check_live_directory(s: &mut Scene) {
    let initial = s.pane().doc.replace(Ok(sample_providers()));
    s.settle();
    scroll(s, 296.);
    let (_, y) = button_center(&mut s.ctx, CODEX);
    let point = (346., y - 10.);
    s.ctx.input.pointer = Some(point);
    for _ in 0..5 {
        s.frame();
    }
    save(&s.target, "providers-hover");
    s.click_pos(point);
    save(&s.target, "providers-expanded");
    let id = s
        .pane()
        .accounts
        .rpc
        .providers
        .iter()
        .find(|p| p.id == "openai-codex")
        .unwrap()
        .catalog[1]
        .id
        .clone();
    assert!(
        s.ctx
            .accessibility()
            .nodes
            .iter()
            .any(|(_, n)| n.role() == Role::Label
                && (n.label() == Some(id.as_str()) || n.value() == Some(id.as_str())))
    );
    s.click_pos(point);
    s.pane().doc = initial;
    scroll(s, -1000.);
}
