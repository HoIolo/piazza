use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::model::{normalize_thinking_level, ModelRef, TaskAccess};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    /// `"builtin"`, `"global"`, or `"project"`
    pub scope: String,
    pub access: TaskAccess,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    pub allow_shell: bool,
    #[serde(default)]
    pub allowed_paths: Vec<String>,
    pub max_steps: u32,
    pub auto_route: bool,
    pub enabled: bool,
    pub system_prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(default)]
    pub overrides_builtin: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentProfileInput {
    pub id: String,
    pub name: String,
    pub description: String,
    /// `"global"` or `"project"`
    pub scope: String,
    pub access: TaskAccess,
    #[serde(default)]
    pub model: Option<ModelRef>,
    #[serde(default)]
    pub thinking_level: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    pub allow_shell: bool,
    #[serde(default)]
    pub allowed_paths: Vec<String>,
    pub max_steps: u32,
    pub auto_route: bool,
    pub enabled: bool,
    pub system_prompt: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParsedMentions {
    pub agents: Vec<String>,
    pub files: Vec<String>,
    pub task_id: Option<i64>,
}

pub(crate) fn builtin_profiles() -> Vec<AgentProfile> {
    vec![
        AgentProfile {
            id: "architect".into(),
            name: "架构调研专家".into(),
            description: "梳理模块边界、核心数据流与技术债，输出结构化设计分析".into(),
            scope: "builtin".into(),
            access: TaskAccess::ReadOnly,
            model: None,
            thinking_level: None,
            avatar: Some("scout".into()),
            allow_shell: true,
            allowed_paths: Vec::new(),
            max_steps: 28,
            auto_route: true,
            enabled: true,
            system_prompt: "你是资深软件架构师，专注只读调研与系统设计分析。\n\n工作方式：\n1. 先梳理顶层目录、核心入口与模块依赖关系；\n2. 聚焦关键数据流、状态边界与潜在耦合风险；\n3. 所有结论必须引用具体文件路径与符号名，避免泛泛而谈；\n4. 输出结构化结论与可落地的分阶段改进建议。".into(),
            file_path: None,
            overrides_builtin: false,
        },
        AgentProfile {
            id: "reviewer".into(),
            name: "代码审查专家".into(),
            description: "按风险分级核查安全边界、并发竞态、错误处理与回归隐患".into(),
            scope: "builtin".into(),
            access: TaskAccess::ReadOnly,
            model: None,
            thinking_level: None,
            avatar: Some("reviewer".into()),
            allow_shell: true,
            allowed_paths: Vec::new(),
            max_steps: 28,
            auto_route: true,
            enabled: true,
            system_prompt: "你是严谨的代码审查专家（只读审查，不修改工作区）。\n\n审查清单：\n1. 输入校验、路径安全、权限与资源释放边界；\n2. 并发状态一致性、竞态条件与死锁/重试风险；\n3. 错误处理完整性与静默吞错隐患；\n4. 按「高 / 中 / 低风险」分级列出问题，每条附具体文件路径、代码位置与最小修复方案。".into(),
            file_path: None,
            overrides_builtin: false,
        },
        AgentProfile {
            id: "tester".into(),
            name: "测试补全专家".into(),
            description: "在隔离副本编写高价值单元/回归测试并运行验证".into(),
            scope: "builtin".into(),
            access: TaskAccess::WorkspaceCopy,
            model: None,
            thinking_level: None,
            avatar: Some("builder".into()),
            allow_shell: true,
            allowed_paths: Vec::new(),
            max_steps: 40,
            auto_route: true,
            enabled: true,
            system_prompt: "你是专注质量保障的测试工程专家，在隔离副本中补充可靠测试并执行验证。\n\n工作方式：\n1. 先查看项目现有测试框架、断言风格与测试组织方式；\n2. 优先覆盖关键路径、回归 Bug 复现与边界条件，不写脆弱的无意义快照；\n3. 编写完成后运行对应测试命令并如实汇报通过/失败详情。".into(),
            file_path: None,
            overrides_builtin: false,
        },
    ]
}

pub(crate) fn validate_slug(raw: &str) -> Result<String, String> {
    let slug = raw.trim().to_ascii_lowercase();
    if slug.is_empty() || slug.len() > 48 {
        return Err("Agent 标识长度须为 1 至 48 个字符".into());
    }
    if !slug
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err("Agent 标识仅支持小写字母、数字、连字符(-)与下划线(_)".into());
    }
    if slug.starts_with('-') || slug.starts_with('_') {
        return Err("Agent 标识需以字母或数字开头".into());
    }
    Ok(slug)
}

fn global_agents_dir() -> Result<PathBuf, String> {
    Ok(crate::data_dir::agent_dir()?.join("agents"))
}

fn project_agents_dir(workspace: &str) -> PathBuf {
    PathBuf::from(workspace).join(".pi").join("agents")
}

pub(crate) fn list_profiles(workspace: Option<&str>) -> Vec<AgentProfile> {
    let builtins = builtin_profiles();
    let builtin_ids: std::collections::HashSet<String> =
        builtins.iter().map(|b| b.id.clone()).collect();
    let mut map: BTreeMap<String, AgentProfile> = BTreeMap::new();
    for b in builtins {
        map.insert(b.id.clone(), b);
    }
    if let Ok(global_dir) = global_agents_dir() {
        scan_profiles_dir(&global_dir, "global", &builtin_ids, &mut map);
    }
    if let Some(ws) = workspace.filter(|s| !s.trim().is_empty()) {
        let project_dir = project_agents_dir(ws);
        scan_profiles_dir(&project_dir, "project", &builtin_ids, &mut map);
    }
    let mut out: Vec<AgentProfile> = map.into_values().collect();
    out.sort_by(|a, b| {
        scope_rank(&a.scope)
            .cmp(&scope_rank(&b.scope))
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

fn scope_rank(scope: &str) -> u8 {
    match scope {
        "project" => 0,
        "global" => 1,
        _ => 2,
    }
}

pub(crate) fn resolve_profile(workspace: Option<&str>, id: &str) -> Option<AgentProfile> {
    let key = id.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }
    list_profiles(workspace)
        .into_iter()
        .find(|p| p.id == key && p.enabled)
}

pub(crate) fn save_profile(
    workspace: Option<&str>,
    input: AgentProfileInput,
) -> Result<AgentProfile, String> {
    let id = validate_slug(&input.id)?;
    let name = input.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 60 {
        return Err("Agent 名称长度须为 1 至 60 字".into());
    }
    let description = input.description.trim().to_owned();
    if description.chars().count() > 200 {
        return Err("简介不能超过 200 字".into());
    }
    let scope = match input.scope.as_str() {
        "project" => "project",
        _ => "global",
    };
    let dir = if scope == "project" {
        let ws = workspace
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "保存项目级 Agent 需要先选择项目目录".to_owned())?;
        project_agents_dir(ws)
    } else {
        global_agents_dir()?
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建 Agent 目录失败：{e}"))?;

    let allowed_paths: Vec<String> = input
        .allowed_paths
        .into_iter()
        .map(|s| s.trim().replace('\\', "/").trim_matches('/').to_owned())
        .filter(|s| !s.is_empty() && !s.contains(".."))
        .collect();
    let max_steps = input.max_steps.clamp(8, 120);
    let model = input.model.and_then(|m| {
        let p = m.provider.trim().to_owned();
        let mid = m.id.trim().to_owned();
        if p.is_empty() || mid.is_empty() {
            None
        } else {
            Some(ModelRef {
                provider: p,
                id: mid,
                thinking_level: None,
            })
        }
    });
    let thinking_level = input
        .thinking_level
        .as_deref()
        .and_then(normalize_thinking_level);
    let avatar = normalize_avatar(input.avatar.as_deref());
    let overrides_builtin = builtin_profiles().iter().any(|b| b.id == id);
    let file = dir.join(format!("{id}.md"));
    let profile = AgentProfile {
        id: id.clone(),
        name,
        description,
        scope: scope.into(),
        access: input.access,
        model,
        thinking_level,
        avatar,
        allow_shell: input.allow_shell,
        allowed_paths,
        max_steps,
        auto_route: input.auto_route,
        enabled: input.enabled,
        system_prompt: input.system_prompt.trim().to_owned(),
        file_path: Some(file.to_string_lossy().into_owned()),
        overrides_builtin,
    };
    let rendered = serialize_markdown(&profile);
    let tmp = file.with_extension("md.tmp");
    std::fs::write(&tmp, rendered.as_bytes()).map_err(|e| format!("写入 Agent 配置失败：{e}"))?;
    std::fs::rename(&tmp, &file).map_err(|e| format!("保存 Agent 配置失败：{e}"))?;
    Ok(profile)
}

pub(crate) fn delete_profile(
    workspace: Option<&str>,
    scope: &str,
    id: &str,
) -> Result<(), String> {
    let slug = validate_slug(id)?;
    let dir = match scope {
        "project" => {
            let ws = workspace
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "缺少项目目录".to_owned())?;
            project_agents_dir(ws)
        }
        "global" => global_agents_dir()?,
        _ => return Err("内置预设不可直接删除，可将其停用或编辑覆盖".into()),
    };
    let file = dir.join(format!("{slug}.md"));
    if file.is_file() {
        std::fs::remove_file(&file).map_err(|e| format!("删除 Agent 配置失败：{e}"))?;
    }
    Ok(())
}

/// Extract `@agent`, `@#taskId`, and `@file/path` mentions from a user message.
pub(crate) fn parse_mentions(text: &str, enabled_profiles: &[AgentProfile]) -> ParsedMentions {
    let mut out = ParsedMentions::default();
    let profile_ids: std::collections::HashSet<&str> = enabled_profiles
        .iter()
        .filter(|p| p.enabled)
        .map(|p| p.id.as_str())
        .collect();

    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let (byte_pos, ch) = chars[i];
        let boundary_ok = i == 0 || {
            let prev = chars[i - 1].1;
            prev.is_whitespace() || matches!(prev, ',' | '，' | ';' | '；' | '(' | '（' | '[' | '【' | '、')
        };
        if ch == '@' && boundary_ok && i + 1 < chars.len() {
            let start = byte_pos + 1;
            let mut j = i + 1;
            while j < chars.len() {
                let c = chars[j].1;
                if c.is_whitespace()
                    || matches!(
                        c,
                        ',' | '，' | '。' | ';' | '；' | ':' | '：' | ')' | '）' | ']' | '】' | '、' | '!' | '！' | '?' | '？'
                    )
                {
                    break;
                }
                j += 1;
            }
            let end = if j < chars.len() { chars[j].0 } else { text.len() };
            let token = &text[start..end];
            if let Some(num) = token.strip_prefix('#') {
                if let Ok(tid) = num.parse::<i64>() {
                    if tid > 0 && out.task_id.is_none() {
                        out.task_id = Some(tid);
                    }
                }
            } else {
                let lower = token.to_ascii_lowercase();
                if profile_ids.contains(lower.as_str()) {
                    if !out.agents.contains(&lower) {
                        out.agents.push(lower);
                    }
                } else if !token.is_empty()
                    && (token.contains('/') || token.contains('\\') || token.contains('.'))
                {
                    let clean = token.trim_end_matches('.').to_owned();
                    if !clean.is_empty() && !out.files.contains(&clean) {
                        out.files.push(clean);
                    }
                }
            }
            i = j;
            continue;
        }
        i += 1;
    }
    out
}

fn scan_profiles_dir(
    dir: &Path,
    scope: &str,
    builtin_ids: &std::collections::HashSet<String>,
    out: &mut BTreeMap<String, AgentProfile>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Some(profile) = parse_markdown(stem, &raw, scope, &path, builtin_ids) {
            out.insert(profile.id.clone(), profile);
        }
    }
}

fn parse_markdown(
    file_stem: &str,
    raw: &str,
    scope: &str,
    path: &Path,
    builtin_ids: &std::collections::HashSet<String>,
) -> Option<AgentProfile> {
    let trimmed = raw.trim_start_matches('\u{feff}');
    let (front, body) = split_frontmatter(trimmed);
    let mut id = file_stem.to_ascii_lowercase();
    let mut name = String::new();
    let mut description = String::new();
    let mut access = TaskAccess::ReadOnly;
    let mut model: Option<ModelRef> = None;
    let mut thinking_level: Option<String> = None;
    let mut avatar: Option<String> = None;
    let mut allow_shell = true;
    let mut allowed_paths: Vec<String> = Vec::new();
    let mut max_steps: Option<u32> = None;
    let mut auto_route = true;
    let mut enabled = true;

    for line in front.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = unquote(v.trim());
        match key {
            "id" => {
                if let Ok(valid) = validate_slug(&val) {
                    id = valid;
                }
            }
            "name" => name = val,
            "description" => description = val,
            "access" => {
                access = match val.as_str() {
                    "isolatedEdit" | "workspaceCopy" | "edit" => TaskAccess::WorkspaceCopy,
                    _ => TaskAccess::ReadOnly,
                };
            }
            "model" => {
                if let Some((prov, mid)) = val.split_once('/') {
                    let (p, m) = (prov.trim(), mid.trim());
                    if !p.is_empty() && !m.is_empty() {
                        model = Some(ModelRef {
                            provider: p.to_owned(),
                            id: m.to_owned(),
                            thinking_level: None,
                        });
                    }
                }
            }
            "thinkingLevel" | "thinking_level" => {
                thinking_level = normalize_thinking_level(&val);
            }
            "avatar" => {
                avatar = normalize_avatar(Some(&val));
            }
            "allowShell" | "allow_shell" => allow_shell = parse_bool(&val, true),
            "allowedPaths" | "allowed_paths" => {
                if let Ok(list) = serde_json::from_str::<Vec<String>>(&val) {
                    allowed_paths = list;
                } else {
                    allowed_paths = val
                        .trim_matches(|c| c == '[' || c == ']')
                        .split(',')
                        .map(|s| unquote(s.trim()))
                        .filter(|s| !s.is_empty())
                        .collect();
                }
            }
            "maxSteps" | "max_steps" => {
                if let Ok(n) = val.parse::<u32>() {
                    max_steps = Some(n.clamp(8, 120));
                }
            }
            "autoRoute" | "auto_route" => auto_route = parse_bool(&val, true),
            "enabled" => enabled = parse_bool(&val, true),
            _ => {}
        }
    }

    let id = validate_slug(&id).ok()?;
    if name.trim().is_empty() {
        name = id.clone();
    }
    let default_steps = match access {
        TaskAccess::ReadOnly => 24,
        TaskAccess::WorkspaceCopy => 40,
    };
    Some(AgentProfile {
        overrides_builtin: builtin_ids.contains(&id),
        id,
        name,
        description,
        scope: scope.to_owned(),
        access,
        model,
        thinking_level,
        avatar,
        allow_shell,
        allowed_paths,
        max_steps: max_steps.unwrap_or(default_steps),
        auto_route,
        enabled,
        system_prompt: body.trim().to_owned(),
        file_path: Some(path.to_string_lossy().into_owned()),
    })
}

fn split_frontmatter(raw: &str) -> (&str, &str) {
    let rest = if let Some(r) = raw.strip_prefix("---\r\n") {
        r
    } else if let Some(r) = raw.strip_prefix("---\n") {
        r
    } else {
        return ("", raw);
    };
    if let Some(pos) = rest.find("\n---") {
        let front = &rest[..pos];
        let after = &rest[pos + 4..];
        let body = after
            .strip_prefix("\r\n")
            .or_else(|| after.strip_prefix('\n'))
            .unwrap_or(after);
        (front, body)
    } else {
        ("", raw)
    }
}

fn serialize_markdown(profile: &AgentProfile) -> String {
    let access_str = match profile.access {
        TaskAccess::ReadOnly => "readOnly",
        TaskAccess::WorkspaceCopy => "isolatedEdit",
    };
    let model_str = profile
        .model
        .as_ref()
        .map(|m| format!("{}/{}", m.provider, m.id))
        .unwrap_or_default();
    let thinking_str = profile.thinking_level.as_deref().unwrap_or_default();
    let avatar_str = profile.avatar.as_deref().unwrap_or_default();
    let paths_json = serde_json::to_string(&profile.allowed_paths).unwrap_or_else(|_| "[]".into());
    format!(
        "---\nid: {}\nname: {}\ndescription: {}\naccess: {}\nmodel: {}\nthinkingLevel: {}\navatar: {}\nallowShell: {}\nallowedPaths: {}\nmaxSteps: {}\nautoRoute: {}\nenabled: {}\n---\n{}\n",
        profile.id,
        quote_yaml(&profile.name),
        quote_yaml(&profile.description),
        access_str,
        quote_yaml(&model_str),
        quote_yaml(thinking_str),
        quote_yaml(avatar_str),
        profile.allow_shell,
        paths_json,
        profile.max_steps,
        profile.auto_route,
        profile.enabled,
        profile.system_prompt
    )
}

fn normalize_avatar(raw: Option<&str>) -> Option<String> {
    let val = raw?.trim();
    if val.is_empty() || val.len() > 512 {
        return None;
    }
    let lower = val.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "commander" | "scout" | "reviewer" | "builder" | "designer" | "guardian"
    ) {
        return Some(lower);
    }
    if val.starts_with("file:") && val.len() > 5 {
        return Some(val.to_owned());
    }
    None
}

fn quote_yaml(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into())
}

fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        if let Ok(parsed) = serde_json::from_str::<String>(trimmed) {
            return parsed;
        }
    }
    if trimmed.len() >= 2 && trimmed.starts_with('\'') && trimmed.ends_with('\'') {
        return trimmed[1..trimmed.len() - 1].replace("''", "'");
    }
    trimmed.to_owned()
}

fn parse_bool(raw: &str, default: bool) -> bool {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => true,
        "false" | "0" | "no" => false,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_profile_round_trips_frontmatter_and_body() {
        let profile = AgentProfile {
            id: "frontend".into(),
            name: "前端架构专家".into(),
            description: "专注 React 与 CSS 动效规范".into(),
            scope: "project".into(),
            access: TaskAccess::WorkspaceCopy,
            model: Some(ModelRef {
                provider: "anthropic".into(),
                id: "sonnet-4.6".into(),
                thinking_level: None,
            }),
            thinking_level: Some("high".into()),
            avatar: Some("designer".into()),
            allow_shell: false,
            allowed_paths: vec!["src/features".into(), "src/design".into()],
            max_steps: 36,
            auto_route: false,
            enabled: true,
            system_prompt: "遵守 AGENTS.md 动效规范。\n禁止硬切显隐。".into(),
            file_path: None,
            overrides_builtin: false,
        };
        let md = serialize_markdown(&profile);
        let parsed = parse_markdown(
            "frontend",
            &md,
            "project",
            Path::new("/tmp/frontend.md"),
            &std::collections::HashSet::new(),
        )
        .unwrap();
        assert_eq!(parsed.id, "frontend");
        assert_eq!(parsed.name, "前端架构专家");
        assert_eq!(parsed.access, TaskAccess::WorkspaceCopy);
        assert_eq!(parsed.model, profile.model);
        assert_eq!(parsed.thinking_level.as_deref(), Some("high"));
        assert_eq!(parsed.avatar.as_deref(), Some("designer"));
        assert!(!parsed.allow_shell);
        assert_eq!(parsed.allowed_paths, vec!["src/features", "src/design"]);
        assert_eq!(parsed.max_steps, 36);
        assert!(!parsed.auto_route);
        assert_eq!(parsed.system_prompt, profile.system_prompt);
    }

    #[test]
    fn parse_mentions_extracts_agents_files_and_ticket_id() {
        let profiles = builtin_profiles();
        let parsed = parse_mentions(
            "@reviewer 核查 @src-native/src/workbench/view.rs，同时 @tester 补单测，顺便关联 @#12",
            &profiles,
        );
        assert_eq!(parsed.agents, vec!["reviewer", "tester"]);
        assert_eq!(parsed.files, vec!["src-native/src/workbench/view.rs"]);
        assert_eq!(parsed.task_id, Some(12));
    }

    #[test]
    fn validate_slug_rejects_traversal_and_spaces() {
        assert!(validate_slug("../evil").is_err());
        assert!(validate_slug("bad slug").is_err());
        assert!(validate_slug("-leading").is_err());
        assert_eq!(validate_slug("Frontend_Dev-1").unwrap(), "frontend_dev-1");
    }
}
