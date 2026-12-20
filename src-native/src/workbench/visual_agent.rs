use std::path::Path;

use cpui::{Context, Offscreen};

use super::WorkbenchTab;
use crate::{
    app::Piazza,
    orchestration::{
        chat_store::{Chat as AgentChat, Reply, Suggestion, Turn},
        domain::{
            ActiveTicketSummary, AttentionItem, AttentionKind, AutonomyLevel, HumanQuestion,
            Mandate, MandateAccess, SourceConfig, SourceKind, SourceRecord, TaskProgress,
            TicketEvent, WorkspacePolicy,
        },
        model::{
            Changes, Check, CheckStatus, ModelRef, Outcome, Report, RunSnapshot, TaskAccess,
            TaskInput, TaskSnapshot, TaskStatus, TestExecution,
        },
        origin::Origin,
    },
    skin,
    visual::{Preview, write_preview},
    visual_fixture::fixture,
};

pub fn capture_agent_views(dir: &Path) {
    let cases: [(&str, bool, fn() -> Piazza); 9] = [
        ("agent-empty-light", false, empty_agent),
        ("agent-empty-dark", true, empty_agent),
        ("agent-active-light", false, active_mission),
        ("agent-active-dark", true, active_mission_drawer_open),
        ("workbench-attention-light", false, attention_workbench),
        ("workbench-attention-dark", true, attention_workbench),
        ("workbench-runs-light", false, runs_workbench),
        ("workbench-agents-dark", true, agents_workbench),
        ("workbench-sources-light", false, sources_workbench),
    ];

    for (name, dark, make) in cases {
        let mut preview = Preview(make());
        let mut context = Context::new(skin::theme(dark));
        let mut target = Offscreen::new(1280.0, 860.0, 1.0).unwrap();
        let start = std::time::Instant::now();
        for i in 0..18 {
            context.input.time = Some(start + std::time::Duration::from_millis(i * 20));
            context.frame(&mut target, &mut preview);
        }
        let frame = target.snapshot();
        write_preview(
            &dir.join(format!("{name}.ppm")),
            frame.width,
            frame.height,
            &frame.pixels,
        )
        .unwrap();
    }

    // Also verify standard 1024x700 desktop window across EVERY redesigned Super Agent view
    for (name, make) in [
        ("agent-empty-1024-light", empty_agent as fn() -> Piazza),
        ("agent-1024-light", active_mission as fn() -> Piazza),
        ("agent-mention-1024-light", active_mission_mention_open as fn() -> Piazza),
        ("agent-drawer-1024-light", active_mission_drawer_open as fn() -> Piazza),
        ("agent-1024-delivery-light", anchored_delivery_mission as fn() -> Piazza),
        ("workbench-runs-1024-light", runs_workbench as fn() -> Piazza),
        ("workbench-agents-1024-light", agents_workbench as fn() -> Piazza),
        ("workbench-attention-1024-light", attention_table_workbench as fn() -> Piazza),
        ("workbench-sources-1024-light", sources_workbench as fn() -> Piazza),
    ] {
        let mut preview = Preview(make());
        let mut context = Context::new(skin::theme(false));
        let mut target = Offscreen::new(1024.0, 700.0, 1.0).unwrap();
        let start = std::time::Instant::now();
        for i in 0..24 {
            context.input.time = Some(start + std::time::Duration::from_millis(i * 25));
            context.frame(&mut target, &mut preview);
        }
        let frame = target.snapshot();
        write_preview(
            &dir.join(format!("{name}.ppm")),
            frame.width,
            frame.height,
            &frame.pixels,
        )
        .unwrap();
    }
}

fn empty_agent() -> Piazza {
    let mut app = fixture(false);
    app.agent_mode = true;
    app.workbench.offline = true;
    app.workbench.cwd = app.cwd.clone();
    app
}

fn sample_chats(cwd: &str) -> Vec<AgentChat> {
    vec![
        AgentChat {
            id: "chat-starlight-1".into(),
            workspace: cwd.into(),
            title: "Super Agent 重构渲染与并行工单落地".into(),
        },
        AgentChat {
            id: "chat-starlight-2".into(),
            workspace: cwd.into(),
            title: "Watchdog 看门狗与 Mandate 边界核查".into(),
        },
    ]
}

fn sample_mandate(id: i64, edit: bool) -> Mandate {
    Mandate {
        id,
        granted_by: "user_direct".into(),
        reason: "用户总控对话派发".into(),
        access_mode: if edit {
            MandateAccess::IsolatedEdit
        } else {
            MandateAccess::ReadOnly
        },
        allowed_paths: vec![],
        allow_shell: edit,
        max_steps: if edit { 40 } else { 24 },
        max_duration_secs: 900,
        max_revisions: 2,
        can_publish: false,
        created_at: 1_764_585_600_000,
    }
}

fn active_run(cwd: &str) -> RunSnapshot {
    RunSnapshot {
        id: 12,
        revision: 5,
        origin: Origin::Conversation {
            session_id: "chat-starlight-1".into(),
        },
        workspace: cwd.into(),
        goal: "重构渲染管线并并行完成暗色主题与回归校验".into(),
        model: ModelRef {
            provider: "anthropic".into(),
            id: "sonnet-4.6".into(),
            thinking_level: Some("high".into()),
        },
        tasks: vec![
            TaskSnapshot {
                id: 101,
                input: TaskInput {
                    title: "梳理核心渲染管线与状态依赖".into(),
                    instruction: "只读排查 renderer.rs 与 layout.rs 中的状态耦合。".into(),
                    access: TaskAccess::ReadOnly,
                    agent_id: Some("architect".into()),
                    thinking_level: Some("max".into()),
                },
                status: TaskStatus::AwaitingAnswer,
                attempt: 1,
                started_at: Some(1_764_585_610_000),
                finished_at: Some(1_764_585_645_000),
                outcome: Some(Outcome::AwaitingAnswer {
                    question: HumanQuestion {
                        question: "浅色模式下卡片外框保留 1px 细描边，还是改用纯阴影层次？".into(),
                        options: vec!["保留 1px 细描边".into(), "纯阴影层次".into()],
                        context: "该决定影响 4 个工作台组件样式一致性。".into(),
                    },
                    report: None,
                }),
                mandate: Some(sample_mandate(1, false)),
                progress: None,
                source_kind: "desktopChat".into(),
                thread_id: Some("chat-starlight-1".into()),
                watchdog_nudges: 0,
                applied_ref: None,
                events: vec![
                    TicketEvent {
                        id: 1,
                        task_id: 101,
                        attempt: 1,
                        kind: "mandate".into(),
                        summary: "已签发授权契约（只读，步数上限 24）".into(),
                        detail: None,
                        created_at: 1_764_585_610_000,
                    },
                    TicketEvent {
                        id: 2,
                        task_id: 101,
                        attempt: 1,
                        kind: "question".into(),
                        summary: "浅色模式下卡片外框保留 1px 细描边，还是改用纯阴影层次？".into(),
                        detail: None,
                        created_at: 1_764_585_645_000,
                    },
                ],
            },
            TaskSnapshot {
                id: 102,
                input: TaskInput {
                    title: "实现 Attention Inbox 卡片与一键补丁落地".into(),
                    instruction: "在独立 Worktree 中完成新组件并运行 cargo check 验证。".into(),
                    access: TaskAccess::WorkspaceCopy,
                    agent_id: None,
                    thinking_level: Some("high".into()),
                },
                status: TaskStatus::AwaitingReview,
                attempt: 1,
                started_at: Some(1_764_585_612_000),
                finished_at: Some(1_764_585_690_000),
                outcome: Some(Outcome::AwaitingReview {
                    report: Report {
                        text: "### 3) 最大文件 Top 15（节选）\n\n| # | 大小 (GB) | 路径 |\n| --- | --- | --- |\n| 14 | 0.64 | `...\\cuda_v12\\cublasLt64_12.dll` |\n| 15 | 0.60 | `...\\AppData\\Local\\b1\\Saved\\D3DDriverByteCodeBlob_81A9F3E0_ushaderprecache` |\n\n（该榜单由 `robocopy /L /S /XJ /MIN:300MB` 对 Users / Windows / Program Files / ProgramData 目录逐一枚举后合并排序；全盘 `Get-ChildItem -Recurse | Sort` 因超 180s 上限未能完成。）\n\n### 4) 专项大小\n\n| 目标 | 大小 |\n| --- | --- |\n| C:\\Windows | **49.12 GB**（System32 9.37 / WinSxS 24.89 / Installer 3.26） |\n| C:\\Windows\\WinSxS | **24.89 GB**（含硬链接，独占远小于此） |\n| `%LOCALAPPDATA%\\Temp` | **0.29 GB** |\n| Downloads | **5.55 GB**（AyuGram 2.08 / Compressed 1.64） |\n| hiberfil.sys | **12.70 GB** |".into(),
                        session_path: None,
                        input_cursor: 0,
                        changes: Some(Changes {
                            files: vec![
                                "src-native/src/workbench/hud.rs".into(),
                                "src-native/src/workbench/attention_card.rs".into(),
                                "src-native/src/workbench/board_view.rs".into(),
                            ],
                            checks: vec![
                                Check {
                                    label: "补丁格式".into(),
                                    status: CheckStatus::Passed,
                                    detail: String::new(),
                                    execution: None,
                                },
                                Check {
                                    label: "Rust 检查 · cargo check".into(),
                                    status: CheckStatus::Passed,
                                    detail: "cargo check 通过".into(),
                                    execution: Some(TestExecution::Local),
                                },
                                Check {
                                    label: "任务验收".into(),
                                    status: CheckStatus::Passed,
                                    detail: "变更完整且符合契约".into(),
                                    execution: None,
                                },
                            ],
                        }),
                    },
                }),
                mandate: Some(sample_mandate(2, true)),
                progress: None,
                source_kind: "desktopChat".into(),
                thread_id: Some("chat-starlight-1".into()),
                watchdog_nudges: 0,
                applied_ref: None,
                events: vec![
                    TicketEvent {
                        id: 3,
                        task_id: 102,
                        attempt: 1,
                        kind: "verify".into(),
                        summary: "补丁已通过校验（3 个文件），等待人工审阅落地".into(),
                        detail: None,
                        created_at: 1_764_585_690_000,
                    },
                ],
            },
            TaskSnapshot {
                id: 103,
                input: TaskInput {
                    title: "补充多分辨率截屏视觉回归用例".into(),
                    instruction: "在独立 Worktree 中补齐浅色/深色离屏视觉回归验证。".into(),
                    access: TaskAccess::WorkspaceCopy,
                    agent_id: Some("tester".into()),
                    thinking_level: Some("medium".into()),
                },
                status: TaskStatus::Running,
                attempt: 1,
                started_at: Some(1_764_585_695_000),
                finished_at: None,
                outcome: None,
                mandate: Some(sample_mandate(3, true)),
                progress: Some(TaskProgress {
                    phase: "tool".into(),
                    tool: Some("run_check".into()),
                    target: None,
                    summary: "run_check cargo test --manifest-path src-native/Cargo.toml".into(),
                    step: 7,
                    updated_at: 1_764_585_720_000,
                }),
                source_kind: "desktopChat".into(),
                thread_id: Some("chat-starlight-1".into()),
                watchdog_nudges: 0,
                applied_ref: None,
                events: vec![],
            },
            TaskSnapshot {
                id: 104,
                input: TaskInput {
                    title: "C 盘空间占用分析（只读）".into(),
                    instruction: "只读统计 C:\\ 顶层目录、最大文件前 15 及系统大户占用情况。".into(),
                    access: TaskAccess::ReadOnly,
                    agent_id: Some("reviewer".into()),
                    thinking_level: Some("low".into()),
                },
                status: TaskStatus::WatchdogPaused,
                attempt: 1,
                started_at: Some(1_764_585_650_000),
                finished_at: Some(1_764_585_700_000),
                outcome: Some(Outcome::WatchdogPaused {
                    reason: "步骤 1-2 已有数据，事件 39/40/41 在 robocopy/GB() 上反复重试并构造几乎相同的 EnumerationOptions 递归枚举，耗时 863 秒进度偏慢。".into(),
                    suggestion: "立即停止重复的 robocopy/GB()，改用一次性命令：Get-ChildItem C:\\ -Force -File | Sort-Object Length -Descending | Select-Object -First 15 FullName,@{n='GB';e={[math]::Round($_.Length/1GB,2)}}，再汇总 C:\\Windows\\Installer、$env:LOCALAPPDATA\\Temp 与 pagefile.sys/hiberfil.sys/swapfile.sys 并直接输出最终报告。".into(),
                    report: None,
                }),
                mandate: Some(sample_mandate(4, false)),
                progress: None,
                source_kind: "desktopChat".into(),
                thread_id: Some("chat-starlight-1".into()),
                watchdog_nudges: 2,
                applied_ref: None,
                events: vec![],
            },
        ],
    }
}

fn sample_attention(cwd: &str) -> Vec<AttentionItem> {
    vec![
        AttentionItem {
            kind: AttentionKind::AwaitingAnswer,
            run_id: 12,
            task_id: 101,
            attempt: 1,
            workspace: cwd.into(),
            chat_id: Some("chat-starlight-1".into()),
            title: "梳理核心渲染管线与状态依赖".into(),
            goal: "重构渲染管线".into(),
            summary: "浅色模式下卡片外框保留 1px 细描边，还是改用纯阴影层次？".into(),
            status: TaskStatus::AwaitingAnswer,
            access: TaskAccess::ReadOnly,
            question: Some(HumanQuestion {
                question: "浅色模式下卡片外框保留 1px 细描边，还是改用纯阴影层次？".into(),
                options: vec!["保留 1px 细描边".into(), "纯阴影层次".into()],
                context: "该决定影响 4 个工作台组件样式一致性。".into(),
            }),
            suggestion: None,
            mandate: Some(sample_mandate(1, false)),
            changed_files: vec![],
            checks: vec![],
            can_apply_patch: false,
            needs_local_test: false,
            applied_ref: None,
        },
        AttentionItem {
            kind: AttentionKind::WatchdogAlert,
            run_id: 12,
            task_id: 104,
            attempt: 1,
            workspace: cwd.into(),
            chat_id: Some("chat-starlight-1".into()),
            title: "C 盘空间占用分析（只读）".into(),
            goal: "重构渲染管线".into(),
            summary: "步骤 1-2 已有数据，事件 39/40/41 在 robocopy/GB() 上反复重试并构造几乎相同的 EnumerationOptions 递归枚举，耗时 863 秒进度偏慢。".into(),
            status: TaskStatus::WatchdogPaused,
            access: TaskAccess::ReadOnly,
            question: None,
            suggestion: Some("立即停止重复的 robocopy/GB()，改用一次性命令：Get-ChildItem C:\\ -Force -File | Sort-Object Length -Descending | Select-Object -First 15 FullName,@{n='GB';e={[math]::Round($_.Length/1GB,2)}}，再汇总 C:\\Windows\\Installer、$env:LOCALAPPDATA\\Temp 与 pagefile.sys/hiberfil.sys/swapfile.sys 并直接输出最终报告。".into()),
            mandate: Some(sample_mandate(4, false)),
            changed_files: vec![],
            checks: vec![],
            can_apply_patch: false,
            needs_local_test: false,
            applied_ref: None,
        },
        AttentionItem {
            kind: AttentionKind::AwaitingReview,
            run_id: 12,
            task_id: 102,
            attempt: 1,
            workspace: cwd.into(),
            chat_id: Some("chat-starlight-1".into()),
            title: "实现 Attention Inbox 卡片与一键补丁落地".into(),
            goal: "重构渲染管线".into(),
            summary: "已在独立 Worktree 完成注意力收件箱与补丁预检落地，并通过 cargo check 与任务验收。".into(),
            status: TaskStatus::AwaitingReview,
            access: TaskAccess::WorkspaceCopy,
            question: None,
            suggestion: None,
            mandate: Some(sample_mandate(2, true)),
            changed_files: vec![
                "src-native/src/workbench/hud.rs".into(),
                "src-native/src/workbench/attention_card.rs".into(),
                "src-native/src/workbench/board_view.rs".into(),
            ],
            checks: vec![],
            can_apply_patch: true,
            needs_local_test: false,
            applied_ref: None,
        },
    ]
}

fn sample_active(cwd: &str) -> Vec<ActiveTicketSummary> {
    vec![ActiveTicketSummary {
        run_id: 12,
        task_id: 103,
        workspace: cwd.into(),
        chat_id: Some("chat-starlight-1".into()),
        title: "补充多分辨率截屏视觉回归用例".into(),
        status: TaskStatus::Running,
        access: TaskAccess::WorkspaceCopy,
        step: 7,
        progress_summary: Some("run_check cargo test --manifest-path src-native/Cargo.toml".into()),
        source_kind: "desktopChat".into(),
    }]
}

fn active_mission() -> Piazza {
    let mut app = empty_agent();
    let cwd = app.cwd.clone();
    app.workbench.selected = "chat-starlight-1".into();
    app.workbench.snapshot.chats = sample_chats(&cwd);
    app.workbench.snapshot.runs = vec![active_run(&cwd)];
    app.workbench.snapshot.attention = sample_attention(&cwd);
    app.workbench.snapshot.active = sample_active(&cwd);
    app.workbench.snapshot.profiles = crate::orchestration::profiles::builtin_profiles();
    app.workbench.snapshot.policy = Some(WorkspacePolicy {
        workspace: cwd.clone(),
        autonomy: AutonomyLevel::Balanced,
        allow_shell_checks: true,
    });
    app.workbench.snapshot.turns = vec![
        Turn {
            id: 1,
            message: "帮我按 Super-agent 论文重构任务编排，同时把暗色主题和视觉回归补齐。".into(),
            state: "ready".into(),
            reply: Some(
                "已结合当前仓库记忆拆分为 **4 个并行工单**：调研与多个隔离 Worktree 编辑同步推进，Watchdog 在后台持续看护进度。".into(),
            ),
            run_id: Some(12),
            error: None,
            suggestions: vec![Suggestion {
                label: "应用已验收补丁".into(),
                prompt: "请总结工单 #102 的改动风险点。".into(),
            }],
            delivery: Some(Reply {
                reply: "工单 #102 已完成并通过 `cargo check`，可在右侧「待你处理」一键应用到工作区或建分支；工单 #101 正在等待你的视觉选择。".into(),
                suggestions: vec![],
            }),
            delivery_after: None,
            target_task_id: None,
        },
        Turn {
            id: 2,
            message: "[Watchdog 纠偏提示] 不要再重复调用相同的 GB() 函数。请一次性补齐最大文件前 15，并汇总 C:\\Windows\\Installer 与 pagefile.sys/hiberfil.sys/swapfile.sys 后直接输出报告。".into(),
            state: "ready".into(),
            reply: Some(String::new()),
            run_id: None,
            error: None,
            suggestions: vec![],
            delivery: None,
            delivery_after: None,
            target_task_id: Some(104),
        },
    ];
    app
}

fn active_mission_drawer_open() -> Piazza {
    let mut app = active_mission();
    app.workbench.show_hud = true;
    app
}

fn active_mission_mention_open() -> Piazza {
    let mut app = active_mission();
    app.workbench.draft = "@".into();
    app
}

fn agents_workbench() -> Piazza {
    let mut app = active_mission();
    app.workbench.open_tab(WorkbenchTab::Agents);
    app.workbench.selected_agent = Some("reviewer".into());
    app
}

fn anchored_delivery_mission() -> Piazza {
    let mut app = active_mission();
    let cwd = app.cwd.clone();
    app.workbench.snapshot.attention.clear();
    app.workbench.snapshot.active.clear();
    let mut run = active_run(&cwd);
    run.id = 2;
    run.goal = "排查 C 盘空间占用".into();
    run.tasks.truncate(1);
    run.tasks[0].id = 4;
    run.tasks[0].input.title = "C 盘空间占用分析（只读）".into();
    run.tasks[0].status = TaskStatus::Succeeded;
    app.workbench.snapshot.runs = vec![run];
    app.workbench.snapshot.turns = vec![
        Turn {
            id: 7,
            message: "帮我看看 c 盘的空间占用情况".into(),
            state: "ready".into(),
            reply: Some("我来开一个只读排查任务，扫描 C 盘空间占用情况。".into()),
            run_id: Some(2),
            error: None,
            suggestions: vec![],
            delivery: Some(Reply {
                reply: "已完成 C 盘只读空间分析，未修改或删除任何文件。\n\n- **总容量**：295.54 GB（已用 **257.68 GB**，剩余 **37.86 GB**）\n- **最大占用**：`C:\\Windows`（49.12 GB）、`hiberfil.sys`（12.70 GB）、`pagefile.sys`（8.00 GB）\n\n| 目标 | 占用 | 建议 |\n| --- | --- | --- |\n| `Downloads` | 5.55 GB | 可按需清理压缩包与旧安装包 |\n| `hiberfil.sys` | 12.70 GB | 无需休眠时可关闭休眠释放 |".into(),
                suggestions: vec![Suggestion {
                    label: "按风险等级生成清理脚本".into(),
                    prompt: "请按低风险优先给出只读检查与手工清理步骤。".into(),
                }],
            }),
            delivery_after: Some(12),
            target_task_id: None,
        },
        Turn {
            id: 10,
            message: "[Watchdog 纠偏提示] 不要再重复调用相同的 GB() 函数，改分目录统计后直接出报告。".into(),
            state: "ready".into(),
            reply: Some(String::new()),
            run_id: None,
            error: None,
            suggestions: vec![],
            delivery: None,
            delivery_after: None,
            target_task_id: Some(4),
        },
        Turn {
            id: 12,
            message: "请按以下建议调整并继续：停止全盘递归，改为分目录用 robocopy /L /S /XJ /BYTES 统计并直接出报告。".into(),
            state: "ready".into(),
            reply: Some("已将你的回复交给工单 #4 并恢复执行。".into()),
            run_id: None,
            error: None,
            suggestions: vec![],
            delivery: None,
            delivery_after: None,
            target_task_id: Some(4),
        },
    ];
    app
}

fn attention_workbench() -> Piazza {
    let mut app = active_mission();
    app.workbench.open_tab(WorkbenchTab::Attention);
    app.workbench.selected_attention = Some(104);
    app
}

fn attention_table_workbench() -> Piazza {
    let mut app = active_mission();
    app.workbench.open_tab(WorkbenchTab::Attention);
    app.workbench.selected_attention = Some(102);
    app
}

fn runs_workbench() -> Piazza {
    let mut app = active_mission();
    app.workbench.open_tab(WorkbenchTab::AllRuns);
    app.workbench.selected_run = Some(12);
    app
}

fn sources_workbench() -> Piazza {
    let mut app = active_mission();
    let cwd = app.cwd.clone();
    app.workbench.open_tab(WorkbenchTab::Sources);
    app.workbench.snapshot.sources = vec![
        SourceRecord {
            id: 1,
            kind: SourceKind::LocalGit,
            workspace: cwd.clone(),
            name: "本地 Git 提交巡检".into(),
            enabled: true,
            config: SourceConfig {
                interval_secs: 60,
                ..Default::default()
            },
            cursor: "28d1423".into(),
            last_polled_at: Some(1_764_585_700_000),
            last_error: None,
        },
        SourceRecord {
            id: 2,
            kind: SourceKind::GithubPoll,
            workspace: cwd,
            name: "GitHub · deepseek-ai/dsh-superagent-prototype".into(),
            enabled: true,
            config: SourceConfig {
                interval_secs: 120,
                repo: "deepseek-ai/dsh-superagent-prototype".into(),
                token: String::new(),
                allowed_authors: vec!["alice".into(), "bob".into()],
                watch_prompt: String::new(),
            },
            cursor: "2026-12-13T04:00:00Z".into(),
            last_polled_at: Some(1_764_585_700_000),
            last_error: None,
        },
    ];
    app
}

#[test]
fn other_conversation_runs_do_not_leak_into_current_or_new_agent_chat() {
    let clean_empty = empty_agent();
    let cwd = clean_empty.cwd.clone();
    let mut other_run = active_run(&cwd);
    other_run.id = 99;
    other_run.origin = Origin::Conversation {
        session_id: "chat-other".into(),
    };

    let mut polluted_empty = empty_agent();
    polluted_empty.workbench.snapshot.runs = vec![other_run];

    let render = |app: Piazza| {
        let mut preview = Preview(app);
        let mut ctx = Context::new(skin::theme(false));
        let mut target = Offscreen::new(1024.0, 700.0, 1.0).unwrap();
        let start = std::time::Instant::now();
        for i in 0..8 {
            ctx.input.time = Some(start + std::time::Duration::from_millis(i * 25));
            ctx.frame(&mut target, &mut preview);
        }
        target.snapshot().pixels.clone()
    };

    assert_eq!(
        render(clean_empty),
        render(polluted_empty),
        "runs from other conversations must never appear in a fresh conversation"
    );

    let clean_active = active_mission();
    let mut polluted_active = active_mission();
    let mut foreign = active_run(&cwd);
    foreign.id = 100;
    foreign.origin = Origin::Conversation {
        session_id: "chat-other".into(),
    };
    polluted_active.workbench.snapshot.runs.push(foreign);

    assert_eq!(
        render(clean_active),
        render(polluted_active),
        "runs from other conversations must never append to the bottom of the current conversation"
    );
}

#[test]
fn delivery_after_renders_final_summary_at_bottom_after_follow_up_turns() {
    let with_delivery = anchored_delivery_mission();
    let mut without_delivery = anchored_delivery_mission();
    without_delivery.workbench.snapshot.turns[0].delivery = None;

    let render = |app: Piazza| {
        let mut preview = Preview(app);
        let mut ctx = Context::new(skin::theme(false));
        let mut target = Offscreen::new(1024.0, 700.0, 1.0).unwrap();
        let start = std::time::Instant::now();
        for i in 0..16 {
            ctx.input.time = Some(start + std::time::Duration::from_millis(i * 25));
            ctx.frame(&mut target, &mut preview);
        }
        target.snapshot().pixels.clone()
    };

    assert_ne!(
        render(with_delivery),
        render(without_delivery),
        "a delivery anchored via delivery_after must render visibly at the bottom of the conversation after follow-up turns"
    );
}
