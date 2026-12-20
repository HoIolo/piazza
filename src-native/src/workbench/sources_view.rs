use cpui::{CursorIcon, IconName, Ui};

use super::{Workbench, attention_card::action_chip, chrome, service::Action};
use crate::{
    form_controls,
    orchestration::domain::{
        AutonomyLevel, SourceConfig, SourceInput, SourceKind, WorkspacePolicy,
    },
    skin,
};

pub fn render(state: &mut Workbench, ui: &mut Ui<'_>, busy: bool) -> Option<Action> {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let card_bg = if dark {
        colors.agent_panel
    } else {
        colors.surface
    };
    let mut action = None;

    ui.scroll()
        .fill()
        .pb(18.0)
        .gap(16.0)
        .children(|ui| {
            // 1. Mandate Policy Card
            let current = state
                .snapshot
                .policy
                .clone()
                .unwrap_or_else(|| WorkspacePolicy::default_for(state.cwd.clone()));
            ui.column()
                .w_fill()
                .p(16.0)
                .gap(12.0)
                .rounded(14.0)
                .bg(card_bg)
                .border(1, colors.agent_border.alpha(0.75))
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(8.0).children(|ui| {
                        ui.text("默认执行权限")
                            .text_size(14.0)
                            .font_semibold()
                            .text_color(colors.primary);
                        ui.spacer();
                        chrome::tactical_tag(
                            ui,
                            &chrome::workspace_name(&state.cwd),
                            colors.secondary,
                            colors.agent_canvas,
                        );
                    });
                    ui.text("控制并行任务默认可使用的权限范围。写入原项目、建分支或对外发布始终需你确认。")
                        .text_size(12.5)
                        .text_color(colors.secondary)
                        .w_fill();

                    ui.row().w_fill().gap(10.0).children(|ui| {
                        for (tier, title, desc) in [
                            (
                                AutonomyLevel::Manual,
                                "手动审批",
                                "只读自动跑；所有代码修改任务先待审批，确认后再执行。",
                            ),
                            (
                                AutonomyLevel::Balanced,
                                "平衡自治（推荐）",
                                "只读与隔离副本修改自动并行；修改落地原项目前统一由你确认。",
                            ),
                            (
                                AutonomyLevel::TrustedLocal,
                                "本地自检",
                                "隔离编辑自动并行，且允许外部白名单触发与本地构建测试自检。",
                            ),
                        ] {
                            let active = current.autonomy == tier;
                            let (_, card) = ui
                                .column()
                                .fill()
                                .p(12.0)
                                .gap(5.0)
                                .rounded(11.0)
                                .bg(if active {
                                    colors.agent_tint
                                } else {
                                    colors.agent_canvas
                                })
                                .border(
                                    1,
                                    if active {
                                        colors.agent_accent.alpha(0.55)
                                    } else {
                                        colors.agent_border.alpha(0.6)
                                    },
                                )
                                .hover(|s| s.bg(colors.agent_tint))
                                .children_with_response(|ui| {
                                    ui.row().w_fill().items_center().gap(6.0).children(|ui| {
                                        chrome::status_dot(
                                            ui,
                                            if active {
                                                colors.agent_accent
                                            } else {
                                                colors.tertiary
                                            },
                                            active,
                                        );
                                        ui.text(title)
                                            .text_size(13.0)
                                            .font_semibold()
                                            .text_color(if active {
                                                colors.agent_accent
                                            } else {
                                                colors.primary
                                            });
                                    });
                                    ui.text(desc)
                                        .text_size(11.5)
                                        .text_color(colors.secondary)
                                        .w_fill();
                                });
                            if card.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if card.clicked() && !busy && !active {
                                action = Some(Action::SetPolicy(WorkspacePolicy {
                                    autonomy: tier,
                                    ..current.clone()
                                }));
                            }
                        }
                    });

                    ui.row().w_fill().items_center().gap(10.0).children(|ui| {
                        ui.text("允许执行只读查询与隔离区构建测试命令")
                            .text_size(12.5)
                            .text_color(colors.primary)
                            .w_fill();
                        let on = current.allow_shell_checks;
                        if action_chip(
                            ui,
                            Some(if on { IconName::Check } else { IconName::Close }),
                            if on { "已启用" } else { "已关闭" },
                            if on { colors.diff_add } else { colors.secondary },
                            if on {
                                colors.diff_add.alpha(if dark { 0.16 } else { 0.10 })
                            } else {
                                colors.agent_canvas
                            },
                            true,
                            busy,
                        ) {
                            action = Some(Action::SetPolicy(WorkspacePolicy {
                                allow_shell_checks: !on,
                                ..current.clone()
                            }));
                        }
                    });
                });

            // 2. Local Git Source (1-click)
            let local_git = state
                .snapshot
                .sources
                .iter()
                .find(|s| s.kind == SourceKind::LocalGit)
                .cloned();
            ui.column()
                .w_fill()
                .p(16.0)
                .gap(10.0)
                .rounded(14.0)
                .bg(card_bg)
                .border(1, colors.agent_border.alpha(0.75))
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(8.0).children(|ui| {
                        ui.icon(IconName::Refresh)
                            .size(14)
                            .text_color(colors.agent_scout)
                            .passive();
                        ui.text("本地 Git 提交自动巡检")
                            .text_size(14.0)
                            .font_semibold()
                            .text_color(colors.primary)
                            .w_fill();
                        let enabled = local_git.as_ref().is_some_and(|s| s.enabled);
                        if action_chip(
                            ui,
                            Some(if enabled { IconName::Check } else { IconName::Plus }),
                            if enabled { "巡检已开启" } else { "一键开启巡检" },
                            if enabled {
                                colors.diff_add
                            } else {
                                colors.agent_accent
                            },
                            if enabled {
                                colors.diff_add.alpha(if dark { 0.16 } else { 0.10 })
                            } else {
                                colors.agent_tint
                            },
                            true,
                            busy,
                        ) {
                            action = Some(Action::UpsertSource(SourceInput {
                                id: local_git.as_ref().map(|s| s.id),
                                kind: SourceKind::LocalGit,
                                workspace: state.cwd.clone(),
                                name: "本地 Git 提交巡检".into(),
                                enabled: !enabled,
                                config: SourceConfig {
                                    interval_secs: 60,
                                    watch_prompt: state.source_prompt.clone(),
                                    ..Default::default()
                                },
                            }));
                        }
                    });
                    ui.text("检测到当前仓库出现新提交时，后台自动只读审查回归风险；仅在发现问题时推送到「待处理」。")
                        .text_size(12.0)
                        .text_color(colors.secondary)
                        .w_fill();
                    if let Some(src) = &local_git {
                        let status_line = match &src.last_error {
                            Some(err) => format!("最近状态：出错（{err}）"),
                            None if !src.cursor.is_empty() => {
                                format!("当前基线提交：{} · 每 {}s 轮询", src.cursor, src.config.interval_secs)
                            }
                            None => "已就绪，等待首次记录仓库基线".into(),
                        };
                        ui.text(status_line)
                            .text_size(11.5)
                            .text_color(colors.tertiary);
                    }
                });

            // 3. GitHub Repository Poll Source (Allowlist-enforced 002-Authorization)
            ui.column()
                .w_fill()
                .p(16.0)
                .gap(12.0)
                .rounded(14.0)
                .bg(card_bg)
                .border(1, colors.agent_border.alpha(0.75))
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(8.0).children(|ui| {
                        ui.icon(IconName::Diagram)
                            .size(14)
                            .text_color(colors.agent_accent)
                            .passive();
                        ui.text("GitHub 仓库事件监听")
                            .text_size(14.0)
                            .font_semibold()
                            .text_color(colors.primary);
                    });
                    ui.text("仅白名单成员的 Issue / PR 评论会触发后台任务，同一讨论下的后续回复会自动路由到对应工单。")
                        .text_size(12.0)
                        .text_color(colors.secondary)
                        .w_fill();

                    ui.row().w_fill().gap(10.0).children(|ui| {
                        ui.column().fill().gap(4.0).children(|ui| {
                            form_controls::field(ui, "仓库（owner/repo）", None, |ui| {
                                form_controls::text_input(ui, &mut state.source_repo)
                                    .compact()
                                    .placeholder("例如：deepseek-ai/dsh-superagent-prototype")
                                    .show();
                            });
                        });
                        ui.column().fill().gap(4.0).children(|ui| {
                            form_controls::field(ui, "授权作者白名单（逗号分隔，必填）", None, |ui| {
                                form_controls::text_input(ui, &mut state.source_authors)
                                    .compact()
                                    .placeholder("例如：alice, bob")
                                    .show();
                            });
                        });
                    });

                    ui.row().w_fill().gap(10.0).items_end().children(|ui| {
                        ui.column().fill().gap(4.0).children(|ui| {
                            form_controls::field(
                                ui,
                                "GitHub PAT Token（可选；私有库或自动回帖需填写）",
                                None,
                                |ui| {
                                    form_controls::text_input(ui, &mut state.source_token)
                                        .compact()
                                        .password()
                                        .revealable()
                                        .placeholder("ghp_...")
                                        .show();
                                },
                            );
                        });
                        let can_add = !busy
                            && !state.source_repo.trim().is_empty()
                            && !state.source_authors.trim().is_empty();
                        if chrome::primary_cta(ui, "添加监听源", !can_add) {
                            let authors: Vec<String> = state
                                .source_authors
                                .split(|c| c == ',' || c == '，' || c == ' ')
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(ToOwned::to_owned)
                                .collect();
                            let repo = std::mem::take(&mut state.source_repo).trim().to_owned();
                            let token = std::mem::take(&mut state.source_token).trim().to_owned();
                            state.source_authors.clear();
                            action = Some(Action::UpsertSource(SourceInput {
                                id: None,
                                kind: SourceKind::GithubPoll,
                                workspace: state.cwd.clone(),
                                name: format!("GitHub · {repo}"),
                                enabled: true,
                                config: SourceConfig {
                                    interval_secs: 120,
                                    repo,
                                    token,
                                    allowed_authors: authors,
                                    watch_prompt: String::new(),
                                },
                            }));
                        }
                    });

                    // Configured GitHub sources
                    let gh_sources: Vec<_> = state
                        .snapshot
                        .sources
                        .iter()
                        .filter(|s| s.kind == SourceKind::GithubPoll)
                        .cloned()
                        .collect();
                    for src in gh_sources {
                        ui.row()
                            .w_fill()
                            .p(10.0)
                            .gap(10.0)
                            .items_center()
                            .rounded(10.0)
                            .bg(colors.agent_canvas)
                            .children(|ui| {
                                chrome::status_dot(
                                    ui,
                                    if src.enabled {
                                        colors.diff_add
                                    } else {
                                        colors.tertiary
                                    },
                                    src.enabled,
                                );
                                ui.column().fill().gap(2.0).children(|ui| {
                                    ui.text(&src.name)
                                        .text_size(13.0)
                                        .font_medium()
                                        .text_color(colors.primary);
                                    let meta = format!(
                                        "白名单：{} · {}",
                                        src.config.allowed_authors.join(", "),
                                        src.last_error
                                            .as_deref()
                                            .unwrap_or(if src.cursor.is_empty() {
                                                "等待首次同步"
                                            } else {
                                                "运行正常"
                                            })
                                    );
                                    ui.text(meta)
                                        .text_size(11.5)
                                        .text_color(colors.secondary)
                                        .truncate();
                                });
                                if action_chip(
                                    ui,
                                    None,
                                    if src.enabled { "暂停" } else { "启用" },
                                    colors.agent_accent,
                                    colors.agent_tint,
                                    false,
                                    busy,
                                ) {
                                    action = Some(Action::UpsertSource(SourceInput {
                                        id: Some(src.id),
                                        kind: src.kind,
                                        workspace: src.workspace.clone(),
                                        name: src.name.clone(),
                                        enabled: !src.enabled,
                                        config: src.config.clone(),
                                    }));
                                }
                                if action_chip(
                                    ui,
                                    Some(IconName::Close),
                                    "删除",
                                    colors.danger_text,
                                    colors.danger_surface,
                                    false,
                                    busy,
                                ) {
                                    action = Some(Action::DeleteSource(src.id));
                                }
                            });
                    }
                });
        });

    action
}
