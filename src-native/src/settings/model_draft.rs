use serde_json::{Value, json};

use super::thinking::{
    map::{self, LevelMap},
    presets::match_preset,
};

pub const CTX_PRESETS: [(&str, &str, u64); 4] = [
    ("128k", "128k", 128_000),
    ("200k", "200k", 200_000),
    ("500k", "500k", 500_000),
    ("1M", "1M", 1_000_000),
];

pub const DEFAULT_CONTEXT: u64 = 128_000;
pub const DEFAULT_OUTPUT: u64 = 16_384;

#[derive(Default, PartialEq)]
pub(super) struct ModelDraft {
    pub provider_key: String,
    pub index: Option<usize>,
    pub id: String,
    pub name: String,
    pub ctx_mode: String,
    pub ctx_custom: String,
    pub max_tokens: String,
    pub reasoning: bool,
    pub thinking_custom: bool,
    pub thinking_expanded: bool,
    pub thinking_map: Option<LevelMap>,
    pub thinking_raw: String,
    pub has_image: bool,
    pub api: String,
}

impl ModelDraft {
    pub fn new(provider_key: &str) -> Self {
        Self {
            provider_key: provider_key.to_owned(),
            ctx_mode: "128k".into(),
            ..Self::default()
        }
    }
}

pub(super) fn from_value(provider_key: &str, idx: usize, m: &Value) -> ModelDraft {
    let ctx = m["contextWindow"].as_u64().unwrap_or(DEFAULT_CONTEXT);
    let preset = CTX_PRESETS.iter().find(|&&(_, _, v)| v == ctx);
    let id = m["id"].as_str().unwrap_or("").to_owned();
    let saved_map = map::from_json(m.get("thinkingLevelMap"));
    let preset_map = match_preset(&id).map(|(_, m)| m);
    let thinking_raw = map::raw_text(saved_map.as_ref().or(preset_map.as_ref()));
    ModelDraft {
        provider_key: provider_key.to_owned(),
        index: Some(idx),
        id,
        name: m["name"].as_str().unwrap_or("").to_owned(),
        ctx_mode: preset.map_or("custom", |p| p.0).to_owned(),
        ctx_custom: ctx.to_string(),
        max_tokens: m["maxTokens"]
            .as_u64()
            .map_or_else(String::new, |v| v.to_string()),
        reasoning: m["reasoning"].as_bool().unwrap_or(false),
        thinking_custom: saved_map.is_some() && saved_map != preset_map,
        thinking_expanded: false,
        thinking_map: saved_map,
        thinking_raw,
        has_image: m["input"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v.as_str() == Some("image"))),
        api: m["api"].as_str().unwrap_or("").to_owned(),
    }
}

fn set_opt(obj: &mut serde_json::Map<String, Value>, k: &str, v: Option<Value>) {
    match v {
        Some(val) => obj.insert(k.into(), val),
        None => obj.remove(k),
    };
}

fn positive(text: &str, label: &str) -> Result<u64, String> {
    text.trim()
        .parse()
        .ok()
        .filter(|&n| n > 0)
        .ok_or_else(|| format!("{label}须填写正整数"))
}

pub(super) fn build_save(d: &ModelDraft, doc: &Value) -> Result<Value, String> {
    let id = d.id.trim().to_owned();
    if id.is_empty() {
        return Err("模型 ID 不能为空".into());
    }
    let models = doc["providers"][&d.provider_key]["models"].as_array();
    let dup = models.is_some_and(|arr| {
        arr.iter()
            .enumerate()
            .any(|(i, m)| Some(i) != d.index && m["id"].as_str() == Some(id.as_str()))
    });
    if dup {
        return Err(format!("模型 ID「{id}」已存在"));
    }
    let ctx = CTX_PRESETS
        .iter()
        .find(|p| p.0 == d.ctx_mode)
        .map(|p| p.2)
        .map_or_else(|| positive(&d.ctx_custom, "上下文窗口"), Ok)?;
    let mut obj = d
        .index
        .and_then(|i| models.and_then(|a| a.get(i)))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    obj.insert("id".into(), json!(id));
    set_opt(
        &mut obj,
        "name",
        (!d.name.trim().is_empty()).then(|| json!(d.name.trim())),
    );
    obj.insert("contextWindow".into(), json!(ctx));
    let max_t = (!d.max_tokens.trim().is_empty())
        .then(|| positive(&d.max_tokens, "最大输出"))
        .transpose()?;
    set_opt(&mut obj, "maxTokens", max_t.map(|n| json!(n)));
    obj.insert("reasoning".into(), json!(d.reasoning));
    let resolved = if d.thinking_custom {
        if d.reasoning && !map::valid_raw(&d.thinking_raw) {
            return Err("请检查思考档位映射，例如 high=high, xhigh=null".into());
        }
        d.thinking_map.clone()
    } else if !d.reasoning {
        None
    } else {
        match_preset(&id).map(|(_, m)| m)
    };
    set_opt(
        &mut obj,
        "thinkingLevelMap",
        resolved.as_ref().map(map::to_json),
    );
    let inputs: &[&str] = if d.has_image {
        &["text", "image"]
    } else {
        &["text"]
    };
    obj.insert("input".into(), json!(inputs));
    set_opt(&mut obj, "api", (!d.api.is_empty()).then(|| json!(d.api)));
    Ok(Value::Object(obj))
}
