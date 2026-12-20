use crate::sidebar_icons::actions as icons;
use cpui::Ui;
use serde_json::json;

use super::{general::read_settings, list_primitives, memory_row, primitives};
use crate::{chat_ui::motion::ease, config, external, memory::MemoryOverview};

pub(super) fn settings_card(
    ui: &mut Ui<'_>,
    overview: Option<&MemoryOverview>,
    status: &mut Option<String>,
) -> bool {
    let mut settings = read_settings();
    let mut enabled = settings["memory"]["enabled"].as_bool().unwrap_or(true);
    let extract = match settings["memory"]["autoExtract"].as_str() {
        Some("signal") => "signal",
        Some("off") => "off",
        _ => "smart",
    };
    let mut auto_dream = settings["memory"]["autoDream"].as_bool().unwrap_or(true);
    let (global_n, project_n) = overview.map_or((0, 0), |o| {
        let g = o.items.iter().filter(|i| i.scope == "global").count();
        (g, o.items.len().saturating_sub(g))
    });
    let main_desc = format!(
        "纯 Markdown 双层隔离存储（全局 {global_n} 条 · 项目 {project_n} 条），支持会话内冻结快照护缓存与本地历史会话检索"
    );
    let extract_desc = match extract {
        "signal" => "仅在识别到偏好/纠错指令且主模型漏记时后台补记，日常问答几乎零开销",
        "off" => "关闭后台提炼，仅通过对话中主模型调用 memory_write 或下方手动管理",
        _ => "强信号漏记兜底 + 长会话低频批抽 + 压缩前提炼，强制关闭思考链且冻结当前会话缓存",
    };
    let dream_desc = memory_row::format_dream(overview.and_then(|o| o.dream.as_ref()));
    let mut dirty = false;
    primitives::card(ui, Some("内置长期记忆"), |ui| {
        if primitives::toggle_row(ui, "启用内置记忆", &main_desc, &mut enabled) {
            ensure_mem(&mut settings)["enabled"] = json!(enabled);
            dirty = true;
        }
        ui.reveal_height("memory-sub-options", enabled, ease, |ui| {
            primitives::divider(ui);
            primitives::row(ui, "后台自动提炼", Some(extract_desc), |ui| {
                if let Some(pick) = primitives::segmented(
                    ui,
                    &[
                        ("smart", "智能节能"),
                        ("signal", "仅强信号"),
                        ("off", "关闭"),
                    ],
                    extract,
                ) {
                    ensure_mem(&mut settings)["autoExtract"] = json!(pick);
                    dirty = true;
                }
            });
            primitives::divider(ui);
            if primitives::toggle_row(ui, "记忆整理去重（Dream）", &dream_desc, &mut auto_dream)
            {
                ensure_mem(&mut settings)["autoDream"] = json!(auto_dream);
                dirty = true;
            }
        });
        if let Some(root) = overview
            .map(|o| o.memory_root.as_str())
            .filter(|s| !s.is_empty())
        {
            primitives::divider(ui);
            primitives::row(ui, "记忆存储目录", Some(root), |ui| {
                if list_primitives::pill_button(ui, Some(icons::OPEN_FOLDER), "打开目录", false)
                {
                    let _ = external::open_with("", root);
                }
            });
        }
    });
    if dirty && let Err(e) = config::settings_path().and_then(|p| config::write_json(&p, &settings))
    {
        *status = Some(e);
    }
    dirty
}

pub(super) fn save_from_dialog(
    cwd: Option<&str>,
    scope: &str,
    id: Option<String>,
    fields: (&str, &str, &str, &str, &str),
) -> Result<(), String> {
    let (title, category, summary, tags_raw, content) = fields;
    if title.trim().is_empty() || content.trim().is_empty() {
        return Err("标题和记忆内容不能为空".into());
    }
    let tags: Vec<String> = tags_raw
        .split(|c: char| c.is_whitespace() || c == ',' || c == '，')
        .map(|t| t.trim().trim_start_matches('#').to_owned())
        .filter(|t| !t.is_empty())
        .collect();
    let summary = summary.trim();
    let input = crate::memory::SaveMemoryInput {
        scope: scope.to_owned(),
        id,
        title: title.trim().to_owned(),
        category: Some(category.to_owned()),
        summary: (!summary.is_empty()).then(|| summary.to_owned()),
        tags: Some(tags),
        content: content.trim().to_owned(),
    };
    crate::memory::save(cwd, input).map(|_| ())
}

fn ensure_mem(settings: &mut serde_json::Value) -> &mut serde_json::Value {
    if !settings["memory"].is_object() {
        settings["memory"] = json!({});
    }
    &mut settings["memory"]
}
