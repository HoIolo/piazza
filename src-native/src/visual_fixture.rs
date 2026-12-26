use crate::{
    app::Piazza,
    protocol::{Message, Model, ToolDetailsMeta, ToolSummary},
    sessions::{ProjectGroup, SessionMeta},
};

pub fn fixture(conversation: bool) -> Piazza {
    let mut app = Piazza::new();
    app.cwd = "piazza".into();
    app.git_branch = Some("main".into());
    app.project_trust = "ask".into();
    app.projects.groups.push(ProjectGroup {
        cwd: app.cwd.clone(),
        name: "piazza".into(),
        sessions: [
            "按 provider 分组模型",
            "侧边聊天的模型选择",
            "终端标签随手切换",
            "排查 Windows 模型配置显示",
            "了解 Super Agent",
            "修复重连超时问题",
        ]
        .into_iter()
        .enumerate()
        .map(|(id, title)| SessionMeta {
            id: id.to_string(),
            path: id.to_string(),
            title: title.into(),
            timestamp: String::new(),
            modified_ms: 0,
            created_ms: 0,
        })
        .collect(),
        latest_ms: 0,
    });
    app.projects.groups.push(ProjectGroup {
        cwd: "Desktop".into(),
        name: "Desktop".into(),
        sessions: [
            "当前桌面有点乱，给我一个整理方案，按文件类型自动归档",
            "排查小米手机待机耗电",
        ]
        .into_iter()
        .enumerate()
        .map(|(id, title)| SessionMeta {
            id: format!("d{id}"),
            path: format!("d{id}"),
            title: title.into(),
            timestamp: String::new(),
            modified_ms: 0,
            created_ms: 0,
        })
        .collect(),
        latest_ms: 0,
    });
    app.chat.connected = true;
    app.chat.thinking_level = "medium".into();
    app.chat.thinking_levels = vec!["off".into(), "low".into(), "medium".into(), "high".into()];
    app.chat.model = Some(Model {
        id: "sonnet-4.6".into(),
        provider: "anthropic".into(),
        name: "Sonnet 4.6".into(),
        context_window: 200_000,
    });
    app.chat.model_choice.clone_from(&app.chat.model);
    app.chat.models = app
        .chat
        .model
        .iter()
        .cloned()
        .map(|m| (Some(m.clone()), m))
        .collect();
    if conversation {
        app.title = "按 provider 分组模型".into();
        app.chat.cwd = app.cwd.clone();
        app.chat.session_file = Some("0".into());
        app.chat.messages = vec![
            Message {
                role: "user".into(),
                text: "把设置里的模型卡片改成按 provider 分组，切换模型时保留每个模型自己的推理强度。".into(),
                timestamp: Some(1_764_585_600_000),
                ..Message::default()
            },
            Message {
                role: "assistant".into(),
                thinking: "先检查 useModelOptions 的分组逻辑，确认 settings.json 的向后兼容结构。".into(),
                tools: vec![
                    ToolSummary {
                        id: "tc-1".into(),
                        name: "read".into(),
                        summary: "src/shared/components/ModelPicker/useModelOptions.ts".into(),
                        args_json: r#"{"path":"src/shared/components/ModelPicker/useModelOptions.ts"}"#.into(),
                    },
                    ToolSummary {
                        id: "tc-2".into(),
                        name: "edit".into(),
                        summary: "src/store/settings.ts".into(),
                        args_json: r#"{"path":"src/store/settings.ts"}"#.into(),
                    },
                ],
                text: "分组逻辑已经在 `useModelOptions` 里了，问题在选择器的状态没有按模型存：\n\n```rust\npub fn resolve_thinking(level: Option<&str>) -> &'static str {\n    // 默认回退到中等推理强度\n    match level {\n        Some(\"high\") => \"high\",\n        _ => \"medium\",\n    }\n}\n```\n\n- `useModelOptions` 只负责分组与排序\n- 落盘仍走原来的备份 + 原子替换".into(),
                timestamp: Some(1_764_585_601_000),
                completed_at: Some("2025-12-01T10:40:17.000Z".into()),
                ..Message::default()
            },
            Message {
                role: "toolResult".into(),
                tool_call_id: Some("tc-2".into()),
                tool_name: Some("edit".into()),
                text: "Updated src/store/settings.ts".into(),
                details: Some(ToolDetailsMeta {
                    diff: "@@ -1,3 +1,5 @@\n-old\n+new1\n+new2\n+new3".into(),
                    additions: Some(12),
                    deletions: Some(3),
                    subagent: None,
                    swarm: None,
                }),
                ..Message::default()
            },
        ];
    }
    app
}
