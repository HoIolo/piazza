use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ToolSummary {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub args_json: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MessageSegment {
    pub kind: String,
    #[serde(alias = "textSignature")]
    pub phase: super::phase::MessagePhase,
    pub text: String,
    pub id: String,
    pub name: String,
    pub summary: String,
    pub args_json: String,
    pub command_arg: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct SubagentStep {
    pub tool: String,
    pub summary: String,
    pub running: bool,
    pub is_error: bool,
    pub duration_ms: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct SubagentMeta {
    pub title: String,
    pub role: String,
    pub task: String,
    pub model: String,
    pub status: String,
    pub duration_ms: u64,
    pub tokens: u64,
    pub step_count: u32,
    pub current_action: String,
    pub steps: Vec<SubagentStep>,
    pub summary: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ToolDetailsMeta {
    pub diff: String,
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
    pub subagent: Option<SubagentMeta>,
    pub swarm: Option<crate::swarm::SwarmView>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct MessageImage {
    pub mime_type: String,
    pub data: std::sync::Arc<String>,
    pub history_ref: Option<std::sync::Arc<String>>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct MessageUsage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub reasoning: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Message {
    pub role: String,
    pub text: String,
    pub images: Vec<MessageImage>,
    pub thinking: String,
    /// True while this live assistant message is actively reasoning (even if the provider,
    /// such as OpenAI Responses without reasoning summaries, emits no thinking text deltas).
    #[serde(skip)]
    pub live_thinking: bool,
    pub tools: Vec<ToolSummary>,
    pub segments: Vec<MessageSegment>,
    pub tool_call_id: Option<String>,
    pub tool_name: Option<String>,
    pub is_error: bool,
    pub error_message: Option<String>,
    /// Presentation only. The original retry messages stay in the session.
    #[serde(skip)]
    pub repeated_errors: usize,
    pub stop_reason: Option<String>,
    pub completed_at: Option<String>,
    pub steered: bool,
    pub command: Option<String>,
    pub exit_code: Option<i32>,
    pub truncated: bool,
    pub details: Option<ToolDetailsMeta>,
    pub timestamp: Option<u64>,
    pub context_tokens: Option<u64>,
    pub usage: Option<MessageUsage>,
    /// Timestamps of subsequent assistant rounds folded into this message by `merge_tool_rounds`.
    #[serde(skip)]
    pub merged_timestamps: Vec<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct ToolExec {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub args_json: String,
    pub command_arg: Option<String>,
    pub output: String,
    pub images: Vec<MessageImage>,
    pub running: bool,
    pub is_error: bool,
    pub diff: String,
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
    pub subagent: Option<SubagentMeta>,
    pub swarm: Option<crate::swarm::SwarmView>,
}

pub fn summarize_args_value(tool_name: &str, args: &Value) -> String {
    let Some(obj) = args.as_object() else {
        return String::new();
    };
    let pick = |keys: &[&str]| -> Option<String> {
        keys.iter().find_map(|k| match obj.get(*k)? {
            Value::String(s) => {
                let t = s.trim();
                (!t.is_empty()).then(|| t.to_owned())
            }
            Value::Array(items) => {
                let parts: Vec<&str> = items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                (!parts.is_empty()).then(|| parts.join("、"))
            }
            _ => None,
        })
    };
    let raw = if tool_name == "bash" {
        pick(&["command"])
    } else if tool_name == "spawn_subagent" || tool_name == "subagent" {
        pick(&["title", "task", "agent"])
    } else if tool_name.starts_with("swarm_") || tool_name.starts_with("board_") {
        pick(&["goal", "name", "worker", "to", "text", "summary", "action"])
    } else if tool_name.starts_with("memory_") {
        pick(&["title", "query", "id", "summary", "scope"])
    } else {
        pick(&[
            "file_path",
            "path",
            "filePath",
            "pattern",
            "query",
            "queries",
            "url",
            "urls",
        ])
    };
    let text = raw.unwrap_or_else(|| {
        obj.keys()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    });
    let compact: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() > 160 {
        format!("{}…", compact.chars().take(160).collect::<String>())
    } else {
        compact
    }
}

pub fn extract_result_text(result: &Value) -> String {
    result
        .get("content")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

pub fn extract_details_meta(result: &Value) -> ToolDetailsMeta {
    let Some(details) = result.get("details").and_then(Value::as_object) else {
        return ToolDetailsMeta::default();
    };
    let diff = details
        .get("patch")
        .or_else(|| details.get("diff"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let num = |keys: &[&str]| {
        keys.iter()
            .find_map(|k| details.get(*k).and_then(Value::as_u64).map(|v| v as u32))
    };
    let subagent = details
        .get("subagent")
        .and_then(|v| serde_json::from_value::<SubagentMeta>(v.clone()).ok());
    let swarm = details
        .get("swarm")
        .and_then(|v| serde_json::from_value::<crate::swarm::SwarmView>(v.clone()).ok());
    ToolDetailsMeta {
        diff,
        additions: num(&["additions", "added", "linesAdded"]),
        deletions: num(&["deletions", "removed", "linesRemoved"]),
        subagent,
        swarm,
    }
}
