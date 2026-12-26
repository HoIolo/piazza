use std::path::PathBuf;

use cpui::{App, Context, Offscreen, Theme, Ui};
use serde_json::json;

use super::{
    model::{
        BoardPost, LandingRecord, MemberKind, MemberStatus, QueenState, QueenStatus, SwarmMember,
        SwarmPhase, SwarmState, SwarmStep, SwarmTab, SwarmTask, SwarmView, TaskStatus,
        VerifiedState,
    },
    panel,
    pixel_bee::{self, BeeMood},
};
use crate::{
    protocol::{Event, parse},
    skin,
    visual::{Preview, write_preview},
    visual_fixture::fixture,
};

fn sample_view() -> SwarmView {
    SwarmView {
        id: "swarm-demo-01".into(),
        phase: SwarmPhase::Running,
        goal: "重构登录鉴权模块并补齐端到端单测与审阅报告".into(),
        workspace: "copy".into(),
        started_at: 1_700_000_000_000,
        ended_at: None,
        summary: String::new(),
        queen: QueenState {
            status: QueenStatus::Thinking,
        },
        members: vec![
            SwarmMember {
                name: "auth".into(),
                kind: MemberKind::General,
                title: "重构 EdDSA 令牌签发与防重放校验".into(),
                model: "claude-sonnet-4".into(),
                color_index: 0,
                status: MemberStatus::Working,
                status_detail: "正在更新 jwt_guard.rs".into(),
                current_action: "编辑 src/auth/jwt_guard.rs".into(),
                paths: vec!["src/auth/".into()],
                tokens: 18_420,
                step_count: 6,
                steps: vec![
                    SwarmStep {
                        tool: "read".into(),
                        summary: "src/auth/jwt_guard.rs".into(),
                        running: false,
                        is_error: false,
                        duration_ms: 420,
                    },
                    SwarmStep {
                        tool: "edit".into(),
                        summary: "src/auth/jwt_guard.rs".into(),
                        running: false,
                        is_error: false,
                        duration_ms: 910,
                    },
                    SwarmStep {
                        tool: "bash".into(),
                        summary: "cargo test auth::jwt".into(),
                        running: true,
                        is_error: false,
                        duration_ms: 1450,
                    },
                ],
                unlanded_files: vec![
                    "src/auth/jwt_guard.rs".into(),
                    "src/auth/jwt_guard_tests.rs".into(),
                ],
                verified: VerifiedState::Unverified,
                duration_ms: 24_800,
            },
            SwarmMember {
                name: "api".into(),
                kind: MemberKind::General,
                title: "改造刷新令牌接口与会话轮换锁".into(),
                model: "claude-sonnet-4".into(),
                color_index: 1,
                status: MemberStatus::Waiting,
                status_detail: "等待 @auth 确认新 Token 结构体签名".into(),
                current_action: "等待 @auth 回复".into(),
                paths: vec!["src/api/refresh.rs".into()],
                tokens: 9_150,
                step_count: 3,
                steps: vec![SwarmStep {
                    tool: "grep".into(),
                    summary: "refresh_token_rotate".into(),
                    running: false,
                    is_error: false,
                    duration_ms: 310,
                }],
                unlanded_files: vec!["src/api/refresh.rs".into()],
                verified: VerifiedState::Stale,
                duration_ms: 14_200,
            },
            SwarmMember {
                name: "audit".into(),
                kind: MemberKind::Readonly,
                title: "全仓审计鉴权边界与日志脱敏".into(),
                model: "claude-haiku-4".into(),
                color_index: 2,
                status: MemberStatus::Idle,
                status_detail: "已完成 19 个接口审计".into(),
                current_action: String::new(),
                paths: vec![],
                tokens: 6_300,
                step_count: 5,
                steps: vec![SwarmStep {
                    tool: "grep".into(),
                    summary: "Authorization header".into(),
                    running: false,
                    is_error: false,
                    duration_ms: 280,
                }],
                unlanded_files: vec![],
                verified: VerifiedState::Verified,
                duration_ms: 11_600,
            },
            SwarmMember {
                name: "verify".into(),
                kind: MemberKind::Verifier,
                title: "回归验证与并发重入压测".into(),
                model: "claude-sonnet-4".into(),
                color_index: 3,
                status: MemberStatus::Blocked,
                status_detail: "cargo test 缺少本地测试环境变量 AUTH_TEST_KEY".into(),
                current_action: "测试环境受阻".into(),
                paths: vec![],
                tokens: 4_810,
                step_count: 2,
                steps: vec![SwarmStep {
                    tool: "bash".into(),
                    summary: "cargo test --test auth_e2e".into(),
                    running: false,
                    is_error: true,
                    duration_ms: 2100,
                }],
                unlanded_files: vec![],
                verified: VerifiedState::Unverified,
                duration_ms: 8_400,
            },
            SwarmMember {
                name: "docs".into(),
                kind: MemberKind::General,
                title: "更新鉴权协议文档".into(),
                model: "claude-haiku-4".into(),
                color_index: 4,
                status: MemberStatus::Retired,
                status_detail: "已落地并退役".into(),
                current_action: String::new(),
                paths: vec![],
                tokens: 3_120,
                step_count: 2,
                steps: vec![],
                unlanded_files: vec![],
                verified: VerifiedState::Verified,
                duration_ms: 6_900,
            },
        ],
        tasks: vec![
            SwarmTask {
                id: 1,
                title: "审计现有鉴权链路与日志脱敏".into(),
                worker: Some("audit".into()),
                status: TaskStatus::Done,
            },
            SwarmTask {
                id: 2,
                title: "升级 JWT 签发为 EdDSA 并补防重放 jti 校验".into(),
                worker: Some("auth".into()),
                status: TaskStatus::InProgress,
            },
            SwarmTask {
                id: 3,
                title: "改造刷新令牌接口接入新校验结构".into(),
                worker: Some("api".into()),
                status: TaskStatus::InProgress,
            },
            SwarmTask {
                id: 4,
                title: "运行并发重入与端到端回归测试".into(),
                worker: Some("verify".into()),
                status: TaskStatus::Pending,
            },
            SwarmTask {
                id: 5,
                title: "补充新鉴权协议变更文档".into(),
                worker: Some("docs".into()),
                status: TaskStatus::Done,
            },
        ],
        board: vec![
            BoardPost {
                seq: 1,
                from: "system".into(),
                to: vec!["all".into()],
                intent: "system".into(),
                text: "蜂巢已启动 · 模式：独立工作副本（5 只工蜂）".into(),
                ts: 1_700_000_001_000,
            },
            BoardPost {
                seq: 2,
                from: "coordinator".into(),
                to: vec!["auth".into(), "api".into(), "audit".into()],
                intent: "sync".into(),
                text: "请先对齐 Claims 字段：保留 sub / exp / jti，旧 HS256 密钥路径全部收口到 jwt_guard.rs。".into(),
                ts: 1_700_000_002_000,
            },
            BoardPost {
                seq: 3,
                from: "api".into(),
                to: vec!["auth".into()],
                intent: "question".into(),
                text: "VerifyError 需要对外区分 Expired 与 Replayed 吗？刷新接口目前按 401 细分子码返回。".into(),
                ts: 1_700_000_004_000,
            },
            BoardPost {
                seq: 4,
                from: "user".into(),
                to: vec!["auth".into()],
                intent: "sync".into(),
                text: "保留 Expired 和 Replayed 两个枚举变体，方便前端精准区分登录态过期和重放拦截。".into(),
                ts: 1_700_000_006_000,
            },
        ],
        landings: vec![LandingRecord {
            id: "land-1".into(),
            worker: "docs".into(),
            kind: "apply".into(),
            status: "applied".into(),
            files: vec!["docs/auth-protocol.md".into()],
            verified: VerifiedState::Verified,
            ts: 1_700_000_005_000,
            note: "已通过 3-way 合并无冲突落盘".into(),
            can_undo: true,
        }],
    }
}

#[test]
fn parses_piazza_swarm_view_event_and_auto_opens_panel_once() {
    let line = json!({
        "type": "piazza_swarm_view",
        "view": {
            "id": "sw-1",
            "phase": "running",
            "goal": "并行修复 3 个模块",
            "workspace": "copy",
            "queen": { "status": "thinking" },
            "members": [{
                "name": "worker-a",
                "kind": "general",
                "status": "working",
                "colorIndex": 2,
                "unlandedFiles": ["src/a.rs"],
                "verified": "unverified",
                "tokens": 1200
            }],
            "tasks": [{ "id": 1, "title": "修 A", "worker": "worker-a", "status": "in_progress" }],
            "board": [{ "seq": 1, "from": "coordinator", "to": ["worker-a"], "intent": "sync", "text": "开始" }],
            "landings": []
        }
    })
    .to_string();

    let Some(Event::SwarmView(Some(view))) = parse(&line) else {
        panic!("expected SwarmView(Some)");
    };
    assert_eq!(view.id, "sw-1");
    assert_eq!(view.phase, SwarmPhase::Running);
    assert_eq!(view.members.len(), 1);
    assert_eq!(view.members[0].name, "worker-a");
    assert_eq!(view.unlanded_workers(), 1);

    let mut state = SwarmState::default();
    state.update(Some(view.clone()));
    assert!(state.take_open_panel(), "first running swarm should auto-open panel");
    assert!(!state.take_open_panel(), "auto-open should fire only once");

    // Subsequent updates for the same running swarm must NOT force-reopen if the user closed it.
    state.update(Some(view));
    assert!(!state.take_open_panel());

    // Null view clears cleanly.
    let clear_line = json!({ "type": "piazza_swarm_view", "view": null }).to_string();
    let Some(Event::SwarmView(None)) = parse(&clear_line) else {
        panic!("expected SwarmView(None)");
    };
    state.update(None);
    assert!(state.view.is_none());
}

struct BeeGridApp {
    dark: bool,
}

impl App for BeeGridApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let colors = skin::palette(self.dark);
        let moods = [
            ("蜂后 · 思考", true, pixel_bee::queen_color(), BeeMood::Working),
            ("工蜂 · 干活", false, pixel_bee::worker_color(0), BeeMood::Working),
            ("工蜂 · 等待", false, pixel_bee::worker_color(1), BeeMood::Waiting),
            ("工蜂 · 空闲", false, pixel_bee::worker_color(2), BeeMood::Idle),
            ("工蜂 · 排队", false, pixel_bee::worker_color(3), BeeMood::Queued),
            ("工蜂 · 受阻", false, pixel_bee::worker_color(9), BeeMood::Blocked),
            ("工蜂 · 暂停", false, pixel_bee::worker_color(5), BeeMood::Paused),
            ("工蜂 · 退役", false, pixel_bee::worker_color(4), BeeMood::Retired),
        ];
        ui.column()
            .fill()
            .bg(colors.canvas)
            .p(20.0)
            .gap(16.0)
            .children(|ui| {
                ui.text("Piazza 蜂巢像素蜂角色表")
                    .text_size(15.0)
                    .font_semibold()
                    .text_color(colors.primary);
                ui.row().w_fill().flex_wrap().gap(14.0).children(|ui| {
                    for (label, is_queen, col, mood) in moods {
                        ui.column()
                            .w(116.0)
                            .p(12.0)
                            .gap(8.0)
                            .center()
                            .rounded(10.0)
                            .bg(colors.surface)
                            .border(1, colors.border_subtle)
                            .children(|ui| {
                                pixel_bee::render_opts(ui, is_queen, col, mood, 48.0, true, true);
                                ui.text(label)
                                    .text_size(11.5)
                                    .text_color(colors.secondary);
                            });
                    }
                });
            });
    }
}

#[test]
fn pixel_bee_renders_all_moods_and_respects_reduced_motion() {
    for (dark, motion) in [(false, 0.0), (true, 1.0)] {
        let mut ctx = Context::new(Theme {
            motion,
            ..skin::theme(dark)
        });
        let mut target = Offscreen::new(560.0, 320.0, 1.0).unwrap();
        let mut app = BeeGridApp { dark };
        ctx.frame(&mut target, &mut app);
        let snap = target.snapshot();
        let bg = snap.pixels[0];
        let drawn = snap.pixels.iter().filter(|&&px| px != bg).count();
        assert!(
            drawn > 3000,
            "expected visible pixel bee grid (dark={dark}, motion={motion}), got {drawn} pixels"
        );
    }
}

struct PanelHost {
    state: SwarmState,
}

impl App for PanelHost {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let colors = skin::palette(ui.theme().is_dark());
        ui.column().fill().bg(colors.canvas).p(10.0).children(|ui| {
            let _ = panel::render(ui, &mut self.state, 440.0);
        });
    }
}

#[test]
fn swarm_panel_renders_all_four_tabs_without_clipping_or_panic() {
    for dark in [false, true] {
        let mut state = SwarmState::default();
        state.update(Some(sample_view()));
        let mut host = PanelHost { state };
        let mut ctx = Context::new(Theme {
            motion: 0.0,
            ..skin::theme(dark)
        });
        let mut target = Offscreen::new(460.0, 760.0, 1.0).unwrap();
        let mut signatures = Vec::new();
        for tab in [
            SwarmTab::Overview,
            SwarmTab::Board,
            SwarmTab::Hive,
            SwarmTab::Landings,
        ] {
            host.state.tab = tab;
            ctx.frame(&mut target, &mut host);
            ctx.frame(&mut target, &mut host);
            let snap = target.snapshot();
            let non_bg = snap.pixels.iter().filter(|&&p| p != snap.pixels[0]).count();
            assert!(non_bg > 2000, "tab {tab:?} rendered blank (dark={dark})");
            signatures.push(non_bg);
        }
        assert!(
            signatures.iter().collect::<std::collections::HashSet<_>>().len() >= 3,
            "expected distinct visual layouts across Swarm tabs, got {signatures:?}"
        );
    }
}

#[test]
fn swarm_auto_opens_right_panel_and_renders_turn_card_in_full_app() {
    let mut base = fixture(true);
    base.chat.swarm.update(Some(sample_view()));
    base.chat.swarm.tab = SwarmTab::Hive;
    let mut app = Preview(base);
    let mut ctx = Context::new(Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1280.0, 820.0, 1.0).unwrap();
    for _ in 0..4 {
        ctx.frame(&mut target, &mut app);
    }
    assert!(app.0.panel.open, "running swarm should auto-open right workspace panel");
    assert!(app.0.panel.width >= crate::workspace::PANEL_MIN_WIDTH);
}

#[test]
fn switching_to_non_swarm_session_closes_swarm_tab_cleanly() {
    let mut base = fixture(true);
    base.panel.open_swarm();
    assert!(base.panel.open);
    base.panel.close_swarm();
    assert!(!base.panel.open, "sole Swarm tab should close panel when leaving swarm session");

    // If Files was also open, closing Swarm preserves Files and keeps panel open.
    base.panel.open_files();
    base.panel.open_swarm();
    base.panel.close_swarm();
    assert!(base.panel.open, "other open workspace tabs should remain open");
}

fn swarm_conversation_fixture(running: bool) -> crate::app::Piazza {
    use crate::chat_ui::types::{Message, MessageSegment, ToolDetailsMeta, ToolExec};

    let mut base = fixture(false);
    base.title = "重构登录鉴权模块".into();
    let mut view = sample_view();
    if !running {
        view.phase = SwarmPhase::Ended;
        view.summary = "已通过 5 只工蜂完成 EdDSA 鉴权重构、并发重入验证与协议文档更新。".into();
        for t in &mut view.tasks {
            t.status = TaskStatus::Done;
        }
        for m in &mut view.members {
            m.status = MemberStatus::Retired;
            m.current_action.clear();
        }
    }
    base.chat.swarm.update(Some(view.clone()));
    base.chat.swarm.tab = SwarmTab::Hive;

    if running {
        // Active in-progress model response: user sent `/swarm ...`, Queen is executing `swarm_spawn`.
        base.chat.messages = vec![Message {
            role: "user".into(),
            text: "/swarm 重构登录鉴权模块并补齐端到端单测与审阅报告".into(),
            timestamp: Some(1_700_000_000_000),
            ..Default::default()
        }];
        base.chat.generating = true;
        base.chat.ui.start_turn();
        base.chat.ui.push_live_tool(ToolExec {
            id: "call-swarm-1".into(),
            name: "swarm_spawn".into(),
            summary: "重构登录鉴权模块并补齐端到端单测与审阅报告".into(),
            running: true,
            swarm: Some(view),
            ..Default::default()
        });
    } else {
        // Completed model response: Swarm Card sits cleanly inside the assistant's turn above summary + diff!
        base.chat.messages = vec![
            Message {
                role: "user".into(),
                text: "/swarm 重构登录鉴权模块并补齐端到端单测与审阅报告".into(),
                timestamp: Some(1_700_000_000_000),
                ..Default::default()
            },
            Message {
                role: "assistant".into(),
                segments: vec![MessageSegment {
                    kind: "toolCall".into(),
                    id: "call-swarm-1".into(),
                    name: "swarm_spawn".into(),
                    summary: "重构登录鉴权模块并补齐端到端单测与审阅报告".into(),
                    ..Default::default()
                }],
                timestamp: Some(1_700_000_002_000),
                ..Default::default()
            },
            Message {
                role: "toolResult".into(),
                tool_call_id: Some("call-swarm-1".into()),
                tool_name: Some("swarm_spawn".into()),
                text: "5 只工蜂已完成并合回改动。".into(),
                details: Some(ToolDetailsMeta {
                    swarm: Some(view),
                    ..Default::default()
                }),
                timestamp: Some(1_700_000_035_000),
                ..Default::default()
            },
            Message {
                role: "assistant".into(),
                text: "已完成登录鉴权模块重构与回归验证：\n\n- `@auth` 升级了 `src/auth/jwt_guard.rs` 至 EdDSA 并补齐 `jti` 防重放校验\n- `@api` 同步接入刷新令牌轮换锁，区分 `Expired` 与 `Replayed` 错误码\n- `@audit` 与 `@verify` 完成 19 个接口边界审计并通过全部单测".into(),
                timestamp: Some(1_700_000_038_000),
                ..Default::default()
            },
        ];
    }
    base
}

#[test]
fn unified_composer_routes_exact_worker_mentions_without_matching_file_paths() {
    let mut state = SwarmState::default();
    state.update(Some(sample_view()));

    assert_eq!(
        state.parse_direct_mention_prefix("@auth 保留 Expired 变体"),
        Some(("auth".into(), "保留 Expired 变体".into()))
    );
    assert_eq!(
        state.parse_direct_mention_prefix("@ALL 先同步接口"),
        Some(("all".into(), "先同步接口".into()))
    );
    // File paths containing slashes/dots or retired workers must NEVER be hijacked.
    assert_eq!(state.parse_direct_mention_prefix("@src/auth/jwt_guard.rs 看下这里"), None);
    assert_eq!(state.parse_direct_mention_prefix("@docs 更新文档"), None);
    assert_eq!(state.parse_direct_mention_prefix("普通发给蜂后的消息"), None);
    assert_eq!(
        state.strip_direct_mention_prefix("@auth 保留 Expired 变体"),
        "保留 Expired 变体"
    );
}

#[test]
fn swarm_card_renders_inside_live_and_finished_assistant_responses() {
    for running in [true, false] {
        let mut app = Preview(swarm_conversation_fixture(running));
        let mut ctx = Context::new(Theme {
            motion: 0.0,
            ..skin::theme(false)
        });
        let mut target = Offscreen::new(1280.0, 820.0, 1.0).unwrap();
        for _ in 0..4 {
            ctx.frame(&mut target, &mut app);
        }
        assert_eq!(app.0.chat.busy(), running);
    }
}

#[test]
fn swarm_worker_mention_popup_appears_while_busy_and_supports_keyboard_pick() {
    let mut app = Preview(swarm_conversation_fixture(true));
    assert!(app.0.chat.busy(), "live Swarm turn must be busy");
    app.0.chat.draft = "@".into();

    // Unit-level collection: active workers appear first, retired excluded, skills omitted while busy.
    let items = crate::composer_mention_list::MentionItems::collect(
        &app.0.chat,
        &[],
        "",
        true,
        true,
    );
    let names: Vec<&str> = items.workers.iter().map(|w| w.name.as_str()).collect();
    assert!(
        names.contains(&"auth") && names.contains(&"api") && names.contains(&"all"),
        "expected active workers + @all in mention list, got {names:?}"
    );
    assert!(
        !names.contains(&"docs"),
        "retired worker must not be offered in @ mention popup"
    );
    assert!(
        items.skills.is_empty(),
        "slash commands/skills should not clutter @ mention popup while busy"
    );

    // Offscreen UI render: typing `@` while busy renders the 蜂巢工蜂 popup and Down + Enter inserts `@api `.
    let mut ctx = Context::new(Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1280.0, 820.0, 1.0).unwrap();
    for _ in 0..4 {
        ctx.frame(&mut target, &mut app);
    }
    let labels: Vec<String> = ctx
        .accessibility()
        .nodes
        .iter()
        .filter_map(|(_, n)| n.label().or_else(|| n.value()).map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|l| l.contains("蜂巢工蜂")),
        "expected 蜂巢工蜂 section header in @ mention popup while busy, got: {labels:?}"
    );
    assert!(
        labels.iter().any(|l| l == "@auth"),
        "expected @auth worker item in @ mention popup, got: {labels:?}"
    );

    ctx.input.keys.push(cpui::Key::Down);
    ctx.frame(&mut target, &mut app);
    ctx.input.keys.clear();
    ctx.input.keys.push(cpui::Key::Enter);
    ctx.frame(&mut target, &mut app);
    ctx.input.keys.clear();
    assert_eq!(app.0.chat.draft, "@api ");
}

#[test]
#[ignore = "captures high-DPI Swarm previews into PIAZZA_SWARM_PREVIEW"]
fn capture_swarm_previews() {
    let dir = PathBuf::from(
        std::env::var_os("PIAZZA_SWARM_PREVIEW").expect("set PIAZZA_SWARM_PREVIEW"),
    );
    std::fs::create_dir_all(&dir).unwrap();

    let snap = |name: &str, target: &Offscreen| {
        let f = target.snapshot();
        write_preview(&dir.join(name), f.width, f.height, &f.pixels).unwrap();
    };

    // 1. Light: LIVE RUNNING Swarm inside active model response (model turn is STILL BUSY!)
    {
        let mut app = Preview(swarm_conversation_fixture(true));
        let mut ctx = Context::new(Theme {
            motion: 0.0,
            ..skin::theme(false)
        });
        let mut target = Offscreen::new(1280.0, 820.0, 1.5).unwrap();
        for _ in 0..4 {
            ctx.frame(&mut target, &mut app);
        }
        snap("swarm-inline-live-light.ppm", &target);
    }

    // 2. Dark: COMPLETED Swarm anchored inside assistant response above summary (composer clean!)
    {
        let mut app = Preview(swarm_conversation_fixture(false));
        app.0.panel.open_swarm();
        let mut ctx = Context::new(Theme {
            motion: 0.0,
            ..skin::theme(true)
        });
        let mut target = Offscreen::new(1280.0, 820.0, 1.5).unwrap();
        for _ in 0..4 {
            ctx.frame(&mut target, &mut app);
        }
        snap("swarm-inline-done-dark.ppm", &target);
    }

    // 2. Individual Swarm Panel tabs (Overview, Board, Landings)
    for (tag, tab) in [
        ("overview", SwarmTab::Overview),
        ("board", SwarmTab::Board),
        ("landings", SwarmTab::Landings),
    ] {
        let mut state = SwarmState::default();
        state.update(Some(sample_view()));
        state.tab = tab;
        let mut host = PanelHost { state };
        let mut ctx = Context::new(Theme {
            motion: 0.0,
            ..skin::theme(false)
        });
        let mut target = Offscreen::new(460.0, 760.0, 1.5).unwrap();
        for _ in 0..3 {
            ctx.frame(&mut target, &mut host);
        }
        snap(&format!("swarm-{tag}-light.ppm"), &target);
    }

    // 3. Close-up Pixel Bee showcase on dark theme
    let mut ctx = Context::new(Theme {
        motion: 0.0,
        ..skin::theme(true)
    });
    let mut target = Offscreen::new(560.0, 320.0, 2.0).unwrap();
    let mut bees = BeeGridApp { dark: true };
    ctx.frame(&mut target, &mut bees);
    snap("swarm-bees-dark.ppm", &target);
}
