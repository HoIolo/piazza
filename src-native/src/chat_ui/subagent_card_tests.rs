use cpui::{App, Context, Offscreen, Ui};
use serde_json::json;

use super::{
    rpc::parse_event,
    state::UiState,
    subagent_card::{format_duration, format_tokens, is_subagent, render_run, resolve_meta},
    types::{SubagentMeta, SubagentStep, ToolExec},
};
use crate::{protocol::Event, skin};

#[test]
fn parses_streaming_tool_execution_update_and_end_subagent_meta() {
    let update_frame = json!({
        "type": "tool_execution_update",
        "toolCallId": "call-sub-1",
        "toolName": "spawn_subagent",
        "partialResult": {
            "content": [{ "type": "text", "text": "正在读取 src/auth.rs" }],
            "details": {
                "subagent": {
                    "title": "排查鉴权逻辑",
                    "role": "explore",
                    "task": "检查 token 过期与重放校验",
                    "model": "DeepSeek Flash",
                    "status": "running",
                    "durationMs": 1420,
                    "tokens": 1280,
                    "stepCount": 2,
                    "currentAction": "正在读取 src/auth.rs",
                    "steps": [
                        { "tool": "grep", "summary": "verify_token", "running": false, "isError": false, "durationMs": 120 },
                        { "tool": "read", "summary": "src/auth.rs", "running": true, "isError": false }
                    ]
                }
            }
        }
    });
    let Event::ToolUpdate { id, output, meta } = parse_event(&update_frame.to_string()).unwrap()
    else {
        panic!("expected ToolUpdate");
    };
    assert_eq!(id, "call-sub-1");
    assert_eq!(output, "正在读取 src/auth.rs");
    let sub = meta.subagent.expect("parsed subagent meta");
    assert_eq!(sub.title, "排查鉴权逻辑");
    assert_eq!(sub.role, "explore");
    assert_eq!(sub.steps.len(), 2);
    assert!(sub.steps[1].running);

    let end_frame = json!({
        "type": "tool_execution_end",
        "toolCallId": "call-sub-1",
        "toolName": "spawn_subagent",
        "isError": false,
        "result": {
            "content": [{ "type": "text", "text": "已定位 1 处重放校验缺失" }],
            "details": {
                "subagent": {
                    "title": "排查鉴权逻辑",
                    "role": "explore",
                    "status": "done",
                    "durationMs": 3650,
                    "tokens": 3420,
                    "stepCount": 3,
                    "steps": [],
                    "summary": "已定位 1 处重放校验缺失"
                }
            }
        }
    });
    let Event::ToolEnd { meta: end_meta, .. } = parse_event(&end_frame.to_string()).unwrap()
    else {
        panic!("expected ToolEnd");
    };
    let done = end_meta.subagent.expect("end subagent meta");
    assert_eq!(done.status, "done");
    assert_eq!(done.tokens, 3420);
}

#[test]
fn resolves_fallback_metadata_before_first_streaming_update() {
    let exec = ToolExec {
        id: "call-sub-init".into(),
        name: "spawn_subagent".into(),
        args_json: json!({
            "title": "梳理路由表",
            "role": "review",
            "task": "审计所有公开 HTTP 路由的权限拦截器"
        })
        .to_string(),
        running: true,
        ..Default::default()
    };
    assert!(is_subagent(&exec));
    let meta = resolve_meta(&exec);
    assert_eq!(meta.title, "梳理路由表");
    assert_eq!(meta.role, "review");
    assert_eq!(meta.status, "running");
    assert_eq!(meta.current_action, "正在启动子代理…");
    assert_eq!(format_duration(820), "820ms");
    assert_eq!(format_duration(4_200), "4.2s");
    assert_eq!(format_tokens(3_420), "3.4k tok");
}

#[test]
fn clicking_subagent_card_toggles_smooth_detail_expansion() {
    struct Harness {
        state: UiState,
        execs: Vec<ToolExec>,
    }

    impl App for Harness {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.state.begin_frame();
            let colors = skin::palette(ui.theme().is_dark());
            let refs: Vec<&ToolExec> = self.execs.iter().collect();
            ui.column()
                .w(680.0)
                .h(540.0)
                .p(24.0)
                .bg(colors.canvas)
                .children(|ui| {
                    render_run(ui, &mut self.state, "sub-test", &refs, None);
                });
        }
    }

    let mut app = Harness {
        state: UiState::default(),
        execs: sample_parallel_subagents(),
    };
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(680.0, 540.0, 1.0).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    let collapsed = target.snapshot().pixels.clone();

    // Click the first subagent card header (~y=64 inside the 24px padded column after parallel header).
    ctx.input.pointer = Some((200.0, 64.0));
    ctx.frame(&mut target, &mut app);
    (ctx.input.pressed, ctx.input.down) = (true, true);
    ctx.frame(&mut target, &mut app);
    (ctx.input.pressed, ctx.input.down, ctx.input.released) = (false, false, true);
    ctx.frame(&mut target, &mut app);
    ctx.input.released = false;
    ctx.frame(&mut target, &mut app);

    assert!(
        app.state.expanded_tools.contains("sub-1"),
        "clicking subagent card header must expand detail panel"
    );
    assert_ne!(collapsed, target.snapshot().pixels);
}

fn sample_parallel_subagents() -> Vec<ToolExec> {
    vec![
        ToolExec {
            id: "sub-1".into(),
            name: "spawn_subagent".into(),
            running: true,
            subagent: Some(SubagentMeta {
                title: "排查鉴权中间件".into(),
                role: "explore".into(),
                task: "检查 JWT EdDSA 验签路径与 jti 防重放逻辑".into(),
                model: "DeepSeek Flash".into(),
                status: "running".into(),
                duration_ms: 2_800,
                tokens: 1_920,
                step_count: 3,
                current_action: "正在读取 src-native/src/auth/jwt_guard.rs".into(),
                steps: vec![
                    SubagentStep {
                        tool: "grep".into(),
                        summary: "verify_token".into(),
                        running: false,
                        is_error: false,
                        duration_ms: Some(140),
                    },
                    SubagentStep {
                        tool: "read".into(),
                        summary: "src-native/src/auth/mod.rs".into(),
                        running: false,
                        is_error: false,
                        duration_ms: Some(95),
                    },
                    SubagentStep {
                        tool: "read".into(),
                        summary: "src-native/src/auth/jwt_guard.rs".into(),
                        running: true,
                        is_error: false,
                        duration_ms: None,
                    },
                ],
                summary: String::new(),
            }),
            ..Default::default()
        },
        ToolExec {
            id: "sub-2".into(),
            name: "spawn_subagent".into(),
            running: false,
            output: "已核对 12 条公开路由，仅 `/api/webhooks/confirm` 缺少幂等键版本检查，建议改为单条 CAS UPDATE。".into(),
            subagent: Some(SubagentMeta {
                title: "审计回调并发竞态".into(),
                role: "review".into(),
                task: "检查支付与回调状态机的并发重入风险并标出文件与行号".into(),
                model: "DeepSeek Flash".into(),
                status: "done".into(),
                duration_ms: 4_100,
                tokens: 3_480,
                step_count: 4,
                current_action: String::new(),
                steps: vec![
                    SubagentStep {
                        tool: "find".into(),
                        summary: "*webhook*".into(),
                        running: false,
                        is_error: false,
                        duration_ms: Some(80),
                    },
                    SubagentStep {
                        tool: "read".into(),
                        summary: "src/pay/checkout_webhook.rs".into(),
                        running: false,
                        is_error: false,
                        duration_ms: Some(110),
                    },
                    SubagentStep {
                        tool: "read".into(),
                        summary: "src/pay/order_store.rs".into(),
                        running: false,
                        is_error: false,
                        duration_ms: Some(130),
                    },
                    SubagentStep {
                        tool: "grep".into(),
                        summary: "UPDATE orders".into(),
                        running: false,
                        is_error: false,
                        duration_ms: Some(90),
                    },
                ],
                summary: "已核对 12 条公开路由，仅 `/api/webhooks/confirm` 缺少幂等键版本检查，建议改为单条 CAS UPDATE。".into(),
            }),
            ..Default::default()
        },
        ToolExec {
            id: "sub-3".into(),
            name: "spawn_subagent".into(),
            running: false,
            output: "已补充 4 项并发重入单元测试，`cargo test auth::` 全部通过。".into(),
            subagent: Some(SubagentMeta {
                title: "补充隔离回归测试".into(),
                role: "worker".into(),
                task: "为令牌轮换与重放拦截补齐单元测试并运行校验".into(),
                model: "Sonnet 4.6".into(),
                status: "done".into(),
                duration_ms: 8_600,
                tokens: 6_150,
                step_count: 5,
                current_action: String::new(),
                steps: vec![
                    SubagentStep {
                        tool: "read".into(),
                        summary: "src/auth/jwt_guard_tests.rs".into(),
                        running: false,
                        is_error: false,
                        duration_ms: Some(90),
                    },
                    SubagentStep {
                        tool: "edit".into(),
                        summary: "src/auth/jwt_guard_tests.rs".into(),
                        running: false,
                        is_error: false,
                        duration_ms: Some(180),
                    },
                    SubagentStep {
                        tool: "bash".into(),
                        summary: "cargo test auth::".into(),
                        running: false,
                        is_error: false,
                        duration_ms: Some(4_200),
                    },
                ],
                summary: "已补充 4 项并发重入单元测试，`cargo test auth::` 全部通过。".into(),
            }),
            ..Default::default()
        },
    ]
}

#[test]
#[ignore = "captures light & dark native subagent cards into PIAZZA_SUBAGENT_PREVIEW"]
fn capture_subagent_cards_preview() {
    struct PreviewCard {
        state: UiState,
        execs: Vec<ToolExec>,
    }

    impl App for PreviewCard {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.state.begin_frame();
            let colors = skin::palette(ui.theme().is_dark());
            let refs: Vec<&ToolExec> = self.execs.iter().collect();
            ui.column()
                .w(740.0)
                .h(620.0)
                .p(28.0)
                .bg(colors.canvas)
                .children(|ui| {
                    render_run(ui, &mut self.state, "sub-preview", &refs, None);
                });
        }
    }

    let dir = std::path::PathBuf::from(
        std::env::var_os("PIAZZA_SUBAGENT_PREVIEW").expect("set PIAZZA_SUBAGENT_PREVIEW"),
    );
    std::fs::create_dir_all(&dir).unwrap();

    for (tag, dark) in [("light", false), ("dark", true)] {
        let mut app = PreviewCard {
            state: UiState::default(),
            execs: sample_parallel_subagents(),
        };
        // Expand card 2 (completed review) so preview shows:
        // - Card 1: running live strip (collapsed)
        // - Card 2: expanded detail body (task + step rail + output well + footer)
        // - Card 3: completed compact single-line card
        app.state.expanded_tools.insert("sub-2".into());
        let mut ctx = Context::new(cpui::Theme {
            motion: 0.0,
            ..skin::theme(dark)
        });
        let mut target = Offscreen::new(740.0, 620.0, 1.5).unwrap();
        for _ in 0..4 {
            ctx.frame(&mut target, &mut app);
        }
        let f = target.snapshot();
        crate::visual::write_preview(
            &dir.join(format!("subagent-{tag}.ppm")),
            f.width,
            f.height,
            &f.pixels,
        )
        .unwrap();
    }
}
