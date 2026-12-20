use cpui::{Align, CursorIcon, FileDialog, IconName, Rect, Side, Sizing, Ui};

use super::{
    AgentDraft, Workbench, attention_card::action_chip, chrome,
    portraits::{self, ALL_PRESETS, AgentRole},
    service::Action,
};
use crate::{
    chat::Chat,
    composer_slider, form_controls,
    orchestration::{
        model::{ModelRef, TaskAccess, VALID_THINKING_LEVELS},
        profiles::{AgentProfile, AgentProfileInput},
    },
    sidebar_menu_ui::check_row,
    skin,
};

pub(super) fn render(
    state: &mut Workbench,
    ui: &mut Ui<'_>,
    chat: &Chat,
    busy: bool,
    avail: f32,
) -> Option<Action> {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let mut action = None;

    // Ensure a selection & draft exist when profiles are loaded
    if state.agent_draft.is_none() && !state.snapshot.profiles.is_empty() {
        let pick = state
            .selected_agent
            .as_deref()
            .and_then(|id| state.snapshot.profiles.iter().find(|p| p.id == id))
            .or_else(|| state.snapshot.profiles.first());
        if let Some(p) = pick {
            state.selected_agent = Some(p.id.clone());
            state.agent_draft = Some(draft_from_profile(p));
        }
    }

    let stage_w = (avail - 2.0).max(480.0);
    let left_w = if stage_w >= 860.0 { 268.0 } else { 220.0 };
    let right_w = (stage_w - left_w - 1.0).max(260.0);
    let right_px = if right_w >= 620.0 {
        layout.large
    } else {
        layout.gutter
    };

    let profiles = state.snapshot.profiles.clone();
    let selected_id = state.selected_agent.clone();
    let creating = state.agent_draft.as_ref().is_some_and(|d| d.creating);

    ui.row().w(stage_w).h_fill().gap(0.0).children(|ui| {
        // Left Roles List
        ui.column()
            .w(left_w)
            .h_fill()
            .p(12.0)
            .gap(8.0)
            .bg(colors.agent_sidebar)
            .children(|ui| {
                ui.row().w_fill().px(2.0).items_center().gap(6.0).children(|ui| {
                    ui.text(format!("角色预设（{}）", profiles.len()))
                        .text_size(12.0)
                        .font_medium()
                        .text_color(colors.secondary);
                    ui.spacer();
                    if action_chip(
                        ui,
                        Some(IconName::Plus),
                        "新建",
                        colors.agent_accent,
                        colors.agent_tint,
                        true,
                        busy,
                    ) {
                        state.selected_agent = None;
                        state.agent_draft = Some(AgentDraft::default());
                    }
                });

                ui.scroll().fill().pr(4.0).gap(6.0).children(|ui| {
                    for profile in &profiles {
                        let active = !creating && selected_id.as_deref() == Some(profile.id.as_str());
                        let bg = if active {
                            colors.agent_tint
                        } else if dark {
                            colors.agent_panel
                        } else {
                            colors.surface
                        };
                        let scope_tag = match profile.scope.as_str() {
                            "project" => "项目",
                            "global" => "全局",
                            _ => "内置",
                        };
                        let (_, row) = ui
                            .row()
                            .w_fill()
                            .p(10.0)
                            .gap(10.0)
                            .items_center()
                            .rounded(10.0)
                            .bg(bg)
                            .border(
                                1,
                                if active {
                                    colors.agent_accent.alpha(0.36)
                                } else {
                                    colors.border
                                },
                            )
                            .hover(|s| s.bg(colors.hover))
                            .children_with_response(|ui| {
                                portraits::circle_for_profile(
                                    ui,
                                    Some(profile),
                                    None,
                                    &profile.access,
                                    34.0,
                                );
                                ui.column().fill().min_w(0.0).gap(3.0).children(|ui| {
                                    ui.row().w_fill().items_center().gap(6.0).children(|ui| {
                                        ui.text(format!("@{}", profile.id))
                                            .text_size(12.5)
                                            .font_semibold()
                                            .text_color(if profile.enabled {
                                                colors.primary
                                            } else {
                                                colors.tertiary
                                            })
                                            .truncate()
                                            .w_fill();
                                        chrome::tactical_tag(
                                            ui,
                                            scope_tag,
                                            colors.secondary,
                                            colors.agent_canvas,
                                        );
                                    });
                                    ui.text(&profile.name)
                                        .text_size(12.5)
                                        .font_medium()
                                        .text_color(colors.primary)
                                        .truncate()
                                        .w_fill();
                                    if !profile.description.is_empty() {
                                        ui.text(&profile.description)
                                            .text_size(11.5)
                                            .text_color(colors.secondary)
                                            .truncate()
                                            .w_fill();
                                    }
                                    ui.row().w_fill().items_center().gap(6.0).children(|ui| {
                                        let access_text = match profile.access {
                                            TaskAccess::ReadOnly => "只读",
                                            TaskAccess::WorkspaceCopy => "隔离修改",
                                        };
                                        ui.text(access_text)
                                            .text_size(11.0)
                                            .text_color(colors.tertiary)
                                            .no_shrink();
                                        if let Some(m) = &profile.model {
                                            ui.text(format!("· {}", short_model_name(m)))
                                                .text_size(11.0)
                                                .text_color(colors.agent_accent)
                                                .truncate()
                                                .w_fill();
                                        } else if let Some(lvl) = profile.thinking_level.as_deref() {
                                            let lbl = composer_slider::thinking_label(lvl);
                                            if !lbl.is_empty() {
                                                ui.text(format!("· 思考:{lbl}"))
                                                    .text_size(11.0)
                                                    .text_color(colors.tertiary)
                                                    .no_shrink();
                                            }
                                        } else if !profile.auto_route {
                                            ui.text("· 仅 @ 触发")
                                                .text_size(11.0)
                                                .text_color(colors.tertiary)
                                                .no_shrink();
                                        }
                                    });
                                });
                            });
                        if row.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if row.clicked() {
                            state.selected_agent = Some(profile.id.clone());
                            state.agent_draft = Some(draft_from_profile(profile));
                        }
                    }
                });
            });

        ui.canvas(1.0, Sizing::FILL).passive().paint(move |p| {
            p.rect(Rect::new(0.0, 0.0, 1.0, p.size().1), colors.border);
        });

        // Right Editor Pane (explicit fixed width prevents overflow)
        ui.column()
            .w(right_w)
            .h_fill()
            .px(right_px)
            .pt(layout.gutter)
            .pb(layout.gutter)
            .children(|ui| {
                let current_profile = state
                    .selected_agent
                    .as_deref()
                    .and_then(|id| profiles.iter().find(|p| p.id == id))
                    .cloned();
                let cwd_opt = (!state.cwd.trim().is_empty()).then(|| state.cwd.clone());
                let picked_avatar_file = ui
                    .file_dialog_result("agent-avatar-pick")
                    .and_then(|paths| paths.first().cloned());
                let mut open_avatar_dialog = false;
                let mut avatar_err: Option<String> = None;
                if let Some(draft) = state.agent_draft.as_mut() {
                    if let Some(path) = picked_avatar_file {
                        match portraits::import_custom_avatar(&path, &draft.id) {
                            Ok(spec) => draft.avatar = Some(spec),
                            Err(err) => avatar_err = Some(err),
                        }
                    }
                    let card_bg = if dark {
                        colors.agent_panel
                    } else {
                        colors.surface
                    };
                    let mut duplicate_now = false;
                    ui.scroll().fill().pr(4.0).pb(8.0).children(|ui| {
                        ui.column()
                            .w_fill()
                            .p(16.0)
                            .gap(13.0)
                            .rounded(12.0)
                            .bg(card_bg)
                            .border(1, colors.border)
                            .children(|ui| {
                                // Editor Header + Primary Actions
                                ui.row().w_fill().items_center().gap(8.0).children(|ui| {
                                    let fallback_role =
                                        AgentRole::fallback_for(Some(&draft.id), &draft.access);
                                    portraits::circle_spec(
                                        ui,
                                        draft.avatar.as_deref(),
                                        fallback_role,
                                        28.0,
                                    );
                                    let heading = if draft.creating {
                                        "新建 Agent 角色".to_owned()
                                    } else {
                                        format!("@{} · {}", draft.id, draft.name)
                                    };
                                    ui.text(heading)
                                        .text_size(14.5)
                                        .font_semibold()
                                        .text_color(colors.primary)
                                        .truncate()
                                        .w_fill();
                                    if !draft.creating
                                        && action_chip(
                                            ui,
                                            None,
                                            "复制新建",
                                            colors.secondary,
                                            colors.hover,
                                            false,
                                            busy,
                                        )
                                    {
                                        duplicate_now = true;
                                    }
                                    if !draft.creating
                                        && draft.original_scope != "builtin"
                                    {
                                        let del_label = if current_profile
                                            .as_ref()
                                            .is_some_and(|p| p.overrides_builtin)
                                        {
                                            "恢复默认"
                                        } else {
                                            "删除"
                                        };
                                        if action_chip(
                                            ui,
                                            Some(IconName::Close),
                                            del_label,
                                            colors.danger_text,
                                            colors.danger_surface,
                                            false,
                                            busy,
                                        ) {
                                            action = Some(Action::DeleteProfile(
                                                cwd_opt.clone(),
                                                draft.original_scope.clone(),
                                                draft.id.clone(),
                                            ));
                                        }
                                    }
                                    let can_save = !busy
                                        && !draft.id.trim().is_empty()
                                        && !draft.name.trim().is_empty();
                                    if action_chip(
                                        ui,
                                        Some(IconName::Check),
                                        "保存",
                                        colors.agent_accent,
                                        colors.agent_tint,
                                        true,
                                        !can_save,
                                    ) {
                                        let input = build_input(draft);
                                        action = Some(Action::SaveProfile(cwd_opt.clone(), input));
                                    }
                                });

                                // Row 0: Avatar Gallery Picker (6 built-in portraits + custom image upload)
                                ui.column().w_fill().gap(6.0).children(|ui| {
                                    ui.text("角色头像（内置形象或上传本地图片）")
                                        .text_size(12.0)
                                        .font_medium()
                                        .text_color(colors.secondary);
                                    ui.flow().w_fill().gap(8.0).children(|ui| {
                                        let fallback_role =
                                            AgentRole::fallback_for(Some(&draft.id), &draft.access);
                                        let active_key = draft
                                            .avatar
                                            .clone()
                                            .unwrap_or_else(|| fallback_role.key().to_owned());
                                        for (role, key, label) in ALL_PRESETS {
                                            let selected = active_key == key;
                                            let (_, chip) = ui
                                                .row()
                                                .h(34.0)
                                                .pl(4.0)
                                                .pr(9.0)
                                                .gap(6.0)
                                                .items_center()
                                                .rounded(999.0)
                                                .bg(if selected {
                                                    colors.agent_tint
                                                } else {
                                                    colors.agent_canvas
                                                })
                                                .border(
                                                    1,
                                                    if selected {
                                                        colors.agent_accent.alpha(0.45)
                                                    } else {
                                                        colors.border
                                                    },
                                                )
                                                .hover(|s| s.bg(colors.hover))
                                                .children_with_response(|ui| {
                                                    portraits::circle(ui, role, 26.0);
                                                    ui.text(label)
                                                        .text_size(11.5)
                                                        .when(selected, |t| t.font_medium())
                                                        .text_color(if selected {
                                                            colors.agent_accent
                                                        } else {
                                                            colors.secondary
                                                        })
                                                        .no_shrink();
                                                });
                                            if chip.hovered() {
                                                ui.set_cursor(CursorIcon::Pointer);
                                            }
                                            if chip.clicked() {
                                                draft.avatar = Some(key.to_owned());
                                            }
                                        }
                                        let is_custom = draft
                                            .avatar
                                            .as_deref()
                                            .is_some_and(|s| s.starts_with("file:"));
                                        let (_, upload) = ui
                                            .row()
                                            .h(34.0)
                                            .px(10.0)
                                            .gap(5.0)
                                            .items_center()
                                            .rounded(999.0)
                                            .bg(if is_custom {
                                                colors.agent_tint
                                            } else {
                                                colors.agent_canvas
                                            })
                                            .border(
                                                1,
                                                if is_custom {
                                                    colors.agent_accent.alpha(0.45)
                                                } else {
                                                    colors.border
                                                },
                                            )
                                            .hover(|s| s.bg(colors.hover))
                                            .children_with_response(|ui| {
                                                if is_custom {
                                                    portraits::circle_spec(
                                                        ui,
                                                        draft.avatar.as_deref(),
                                                        fallback_role,
                                                        22.0,
                                                    );
                                                } else {
                                                    ui.icon(IconName::Image)
                                                        .size(13)
                                                        .text_color(colors.secondary)
                                                        .passive();
                                                }
                                                ui.text(if is_custom {
                                                    "更换本地头像"
                                                } else {
                                                    "上传图片"
                                                })
                                                .text_size(11.5)
                                                .text_color(if is_custom {
                                                    colors.agent_accent
                                                } else {
                                                    colors.secondary
                                                })
                                                .no_shrink();
                                            });
                                        if upload.hovered() {
                                            ui.set_cursor(CursorIcon::Pointer);
                                        }
                                        if upload.clicked() {
                                            open_avatar_dialog = true;
                                        }
                                    });
                                });

                                // Row 1: @slug + Display Name
                                ui.row().w_fill().gap(10.0).children(|ui| {
                                    ui.column().fill().min_w(0.0).gap(4.0).children(|ui| {
                                        form_controls::field(ui, "@触发标识（英文/数字/-）", None, |ui| {
                                            form_controls::text_input(ui, &mut draft.id)
                                                .compact()
                                                .placeholder("例如：frontend、sql-expert")
                                                .disabled(!draft.creating)
                                                .show();
                                        });
                                    });
                                    ui.column().fill().min_w(0.0).gap(4.0).children(|ui| {
                                        form_controls::field(ui, "显示名称", None, |ui| {
                                            form_controls::text_input(ui, &mut draft.name)
                                                .compact()
                                                .placeholder("例如：前端样式专家")
                                                .show();
                                        });
                                    });
                                });

                                // Row 2: 1-line summary description
                                form_controls::field(
                                    ui,
                                    "职责简介（供 @ 提示与 Router 自动分流参考）",
                                    None,
                                    |ui| {
                                        form_controls::text_input(ui, &mut draft.description)
                                            .compact()
                                            .placeholder("一句话说明擅长领域与边界")
                                            .show();
                                    },
                                );

                                // Row 3: Scope + Access Mode
                                ui.row().w_fill().gap(10.0).children(|ui| {
                                    ui.column().fill().min_w(0.0).gap(5.0).children(|ui| {
                                        ui.text("生效范围")
                                            .text_size(12.0)
                                            .font_medium()
                                            .text_color(colors.secondary);
                                        ui.row().w_fill().gap(6.0).children(|ui| {
                                            for (val, label) in [
                                                ("global", "全局通用"),
                                                ("project", "仅当前项目"),
                                            ] {
                                                let disabled = val == "project" && cwd_opt.is_none();
                                                if choice_pill(
                                                    ui,
                                                    label,
                                                    draft.scope == val,
                                                    disabled,
                                                ) {
                                                    draft.scope = val.into();
                                                }
                                            }
                                        });
                                    });
                                    ui.column().fill().min_w(0.0).gap(5.0).children(|ui| {
                                        ui.text("默认权限")
                                            .text_size(12.0)
                                            .font_medium()
                                            .text_color(colors.secondary);
                                        ui.row().w_fill().gap(6.0).children(|ui| {
                                            if choice_pill(
                                                ui,
                                                "只读调研",
                                                draft.access == TaskAccess::ReadOnly,
                                                false,
                                            ) {
                                                draft.access = TaskAccess::ReadOnly;
                                            }
                                            if choice_pill(
                                                ui,
                                                "隔离副本修改",
                                                draft.access == TaskAccess::WorkspaceCopy,
                                                false,
                                            ) {
                                                draft.access = TaskAccess::WorkspaceCopy;
                                            }
                                        });
                                    });
                                });

                                // Row 4: Dedicated Model Picker + Thinking Level + Max Steps
                                ui.row().w_fill().gap(10.0).items_end().children(|ui| {
                                    ui.column().fill().min_w(0.0).gap(5.0).children(|ui| {
                                        ui.text("专属模型（留空则继承对话模型）")
                                            .text_size(12.0)
                                            .font_medium()
                                            .text_color(colors.secondary);
                                        model_selector(ui, &mut draft.model, chat);
                                    });
                                    ui.column().w(148.0).gap(5.0).children(|ui| {
                                        ui.text("思考强度")
                                            .text_size(12.0)
                                            .font_medium()
                                            .text_color(colors.secondary);
                                        thinking_selector(ui, &mut draft.thinking_level);
                                    });
                                    ui.column().w(88.0).gap(4.0).children(|ui| {
                                        form_controls::field(ui, "最大步数", None, |ui| {
                                            form_controls::text_input(ui, &mut draft.max_steps_text)
                                                .compact()
                                                .placeholder("28")
                                                .show();
                                        });
                                    });
                                });

                                // Row 5: Toggles (Enabled / Auto-Route / Shell)
                                ui.flow().w_fill().gap(8.0).children(|ui| {
                                    if toggle_chip(ui, "启用角色", draft.enabled) {
                                        draft.enabled = !draft.enabled;
                                    }
                                    if toggle_chip(ui, "允许自动分流", draft.auto_route) {
                                        draft.auto_route = !draft.auto_route;
                                    }
                                    if toggle_chip(ui, "允许受控 Shell 命令", draft.allow_shell) {
                                        draft.allow_shell = !draft.allow_shell;
                                    }
                                });

                                // Row 6: Optional Allowed Paths
                                form_controls::field(
                                    ui,
                                    "允许访问目录（可选，逗号分隔；留空表示整个项目）",
                                    None,
                                    |ui| {
                                        form_controls::text_input(
                                            ui,
                                            &mut draft.allowed_paths_text,
                                        )
                                        .compact()
                                        .placeholder("例如：src/features, tests")
                                        .show();
                                    },
                                );

                                // Row 7: System Prompt (Markdown)
                                ui.column().w_fill().gap(5.0).children(|ui| {
                                    ui.text("专属系统提示词（定义角色人设、审查清单或编码规范）")
                                        .text_size(12.0)
                                        .font_medium()
                                        .text_color(colors.secondary);
                                    ui.column()
                                        .w_fill()
                                        .p(10.0)
                                        .rounded(9.0)
                                        .bg(colors.agent_canvas)
                                        .border(1, colors.border)
                                        .children(|ui| {
                                            ui.textarea(&mut draft.system_prompt)
                                                .multiline(6)
                                                .bare()
                                                .placeholder("输入该角色的专属指令、关注重点与输出规范…")
                                                .w_fill();
                                        });
                                });

                                // Subtle file path info
                                if let Some(path) = current_profile
                                    .as_ref()
                                    .and_then(|p| p.file_path.as_deref())
                                    .filter(|_| !draft.creating)
                                {
                                    ui.text(format!("配置文件：{path}"))
                                        .text_size(11.0)
                                        .text_color(colors.tertiary)
                                        .truncate()
                                        .w_fill();
                                } else if !draft.creating && draft.original_scope == "builtin" {
                                    ui.text("内置预设：点击「保存」将在本地生成可自由定制的 .md 配置文件")
                                        .text_size(11.0)
                                        .text_color(colors.tertiary)
                                        .w_fill();
                                }
                            });
                    });
                    if duplicate_now {
                        let mut copy = draft.clone();
                        copy.creating = true;
                        copy.original_scope = copy.scope.clone();
                        copy.id = format!("{}-custom", copy.id);
                        copy.name = format!("{}（副本）", copy.name);
                        state.selected_agent = None;
                        state.agent_draft = Some(copy);
                    }
                    if matches!(action, Some(Action::SaveProfile(..))) {
                        if let Some(d) = state.agent_draft.as_mut() {
                            d.creating = false;
                            d.original_scope = d.scope.clone();
                            state.selected_agent = Some(d.id.trim().to_ascii_lowercase());
                        }
                    } else if matches!(action, Some(Action::DeleteProfile(..))) {
                        state.agent_draft = None;
                        state.selected_agent = None;
                    }
                }
                if open_avatar_dialog {
                    ui.show_file_dialog(
                        "agent-avatar-pick",
                        FileDialog::open_files()
                            .title("选择 Agent 自定义头像")
                            .filter("图片", &["png", "jpg", "jpeg", "bmp"]),
                    );
                }
                if let Some(err) = avatar_err {
                    state.error = Some(err);
                }
            });
    });

    action
}

fn draft_from_profile(p: &AgentProfile) -> AgentDraft {
    AgentDraft {
        creating: false,
        original_scope: p.scope.clone(),
        id: p.id.clone(),
        name: p.name.clone(),
        description: p.description.clone(),
        scope: if p.scope == "project" {
            "project".into()
        } else {
            "global".into()
        },
        access: p.access.clone(),
        model: p.model.clone(),
        thinking_level: p.thinking_level.clone(),
        avatar: p.avatar.clone(),
        allow_shell: p.allow_shell,
        allowed_paths_text: p.allowed_paths.join(", "),
        max_steps_text: p.max_steps.to_string(),
        auto_route: p.auto_route,
        enabled: p.enabled,
        system_prompt: p.system_prompt.clone(),
    }
}

fn build_input(draft: &AgentDraft) -> AgentProfileInput {
    let allowed_paths = draft
        .allowed_paths_text
        .split(|c| c == ',' || c == '，' || c == ';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    let max_steps = draft
        .max_steps_text
        .trim()
        .parse::<u32>()
        .unwrap_or(match draft.access {
            TaskAccess::ReadOnly => 24,
            TaskAccess::WorkspaceCopy => 40,
        })
        .clamp(8, 120);
    AgentProfileInput {
        id: draft.id.clone(),
        name: draft.name.clone(),
        description: draft.description.clone(),
        scope: draft.scope.clone(),
        access: draft.access.clone(),
        model: draft.model.clone(),
        thinking_level: draft.thinking_level.clone(),
        avatar: draft.avatar.clone(),
        allow_shell: draft.allow_shell,
        allowed_paths,
        max_steps,
        auto_route: draft.auto_route,
        enabled: draft.enabled,
        system_prompt: draft.system_prompt.clone(),
    }
}

fn choice_pill(ui: &mut Ui<'_>, label: &str, active: bool, disabled: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .h(28.0)
        .px(10.0)
        .center()
        .rounded(8.0)
        .bg(if active {
            colors.agent_tint
        } else {
            colors.agent_canvas
        })
        .border(
            1,
            if active {
                colors.agent_accent.alpha(0.40)
            } else {
                colors.border
            },
        )
        .hover(|s| s.bg(colors.hover))
        .disabled(disabled)
        .children_with_response(|ui| {
            ui.text(label)
                .text_size(12.0)
                .when(active, |t| t.font_medium())
                .text_color(if active {
                    colors.agent_accent
                } else {
                    colors.secondary
                })
                .no_shrink();
        });
    if !disabled && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    !disabled && resp.clicked()
}

fn toggle_chip(ui: &mut Ui<'_>, label: &str, on: bool) -> bool {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let fg = if on {
        colors.agent_accent
    } else {
        colors.secondary
    };
    let bg = if on {
        colors.agent_tint
    } else {
        colors.agent_canvas
    };
    let (_, resp) = ui
        .row()
        .h(28.0)
        .px(10.0)
        .gap(5.0)
        .items_center()
        .rounded(8.0)
        .bg(bg)
        .border(
            1,
            if on {
                colors.agent_accent.alpha(0.36)
            } else {
                colors.border
            },
        )
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(if on { IconName::Check } else { IconName::Close })
                .size(12)
                .text_color(fg)
                .passive();
            ui.text(label)
                .text_size(12.0)
                .text_color(fg)
                .no_shrink();
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

fn model_selector(ui: &mut Ui<'_>, selected: &mut Option<ModelRef>, chat: &Chat) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let label = match selected {
        Some(m) => {
            chat.models
                .iter()
                .find(|(_, opt)| opt.provider == m.provider && opt.id == m.id)
                .map(|(_, opt)| format!("{} · {}", opt.name, opt.provider))
                .unwrap_or_else(|| format!("{}/{}", m.provider, m.id))
        }
        None => "继承当前对话模型".into(),
    };
    let (_, trigger) = ui
        .row()
        .w_fill()
        .h(30.0)
        .px(10.0)
        .gap(6.0)
        .items_center()
        .rounded(8.0)
        .bg(colors.agent_canvas)
        .border(1, colors.border)
        .hover(|s| s.border(1, colors.border_strong))
        .children_with_response(|ui| {
            ui.text(label)
                .text_size(12.5)
                .text_color(colors.primary)
                .truncate()
                .w_fill();
            ui.icon(IconName::ChevronDown)
                .size(12)
                .text_color(colors.tertiary)
                .passive();
        });
    if trigger.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let mut picked: Option<Option<ModelRef>> = None;
    ui.popover(&trigger)
        .side(Side::Bottom)
        .align(Align::Start)
        .w(280.0)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.palette_radius,
            colors.popover_shadow,
        )
        .children(|ui| {
            ui.scroll().w_fill().max_h(240.0).children(|ui| {
                if check_row(
                    ui,
                    IconName::Refresh,
                    "继承当前对话模型",
                    None,
                    selected.is_none(),
                )
                .clicked()
                {
                    picked = Some(None);
                    ui.close_popover();
                }
                for (_, opt) in &chat.models {
                    let is_sel = selected
                        .as_ref()
                        .is_some_and(|m| m.provider == opt.provider && m.id == opt.id);
                    if check_row(
                        ui,
                        IconName::Cube,
                        &opt.name,
                        Some(&opt.provider),
                        is_sel,
                    )
                    .clicked()
                    {
                        picked = Some(Some(ModelRef {
                            provider: opt.provider.clone(),
                            id: opt.id.clone(),
                            thinking_level: None,
                        }));
                        ui.close_popover();
                    }
                }
            });
        });
    if let Some(next) = picked {
        *selected = next;
    }
}

fn short_model_name(m: &ModelRef) -> &str {
    m.id.rsplit('/').next().unwrap_or(&m.id)
}

fn thinking_selector(ui: &mut Ui<'_>, selected: &mut Option<String>) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let label = match selected.as_deref() {
        Some(lvl) => {
            let text = composer_slider::thinking_label(lvl);
            if text.is_empty() {
                "自动（动态决定）".to_owned()
            } else {
                format!("固定 · {text}")
            }
        }
        None => "自动（动态决定）".to_owned(),
    };
    let (_, trigger) = ui
        .row()
        .w_fill()
        .h(30.0)
        .px(10.0)
        .gap(6.0)
        .items_center()
        .rounded(8.0)
        .bg(colors.agent_canvas)
        .border(1, colors.border)
        .hover(|s| s.border(1, colors.border_strong))
        .children_with_response(|ui| {
            ui.text(label)
                .text_size(12.5)
                .text_color(colors.primary)
                .truncate()
                .w_fill();
            ui.icon(IconName::ChevronDown)
                .size(12)
                .text_color(colors.tertiary)
                .passive();
        });
    if trigger.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let mut picked: Option<Option<String>> = None;
    ui.popover(&trigger)
        .side(Side::Bottom)
        .align(Align::Start)
        .w(212.0)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.palette_radius,
            colors.popover_shadow,
        )
        .children(|ui| {
            ui.scroll().w_fill().max_h(260.0).children(|ui| {
                if check_row(
                    ui,
                    IconName::Sparkle,
                    "自动（主 Agent 动态决定）",
                    None,
                    selected.is_none(),
                )
                .clicked()
                {
                    picked = Some(None);
                    ui.close_popover();
                }
                for lvl in VALID_THINKING_LEVELS {
                    let text = composer_slider::thinking_label(lvl);
                    let is_sel = selected.as_deref() == Some(lvl);
                    if check_row(ui, IconName::Check, text, Some(lvl), is_sel).clicked() {
                        picked = Some(Some(lvl.to_owned()));
                        ui.close_popover();
                    }
                }
            });
        });
    if let Some(next) = picked {
        *selected = next;
    }
}
