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

#[derive(Default)]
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
    pub thinking_map: Option<LevelMap>,
    pub thinking_raw: String,
    pub has_image: bool,
    pub api: String,
}

pub(super) struct ModelSave {
    pub provider_key: String,
    pub index: Option<usize>,
    pub model: Value,
}

pub(super) fn from_value(provider_key: &str, idx: usize, m: &Value) -> ModelDraft {
    let ctx = m["contextWindow"].as_u64().unwrap_or(200_000);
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
        thinking_custom: saved_map.is_some(),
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

pub(super) fn build_save(d: &ModelDraft, doc: &Value) -> Result<ModelSave, String> {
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
        .or_else(|| d.ctx_custom.trim().parse::<u64>().ok().filter(|&n| n > 0))
        .unwrap_or(200_000);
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
    let max_t = d.max_tokens.trim().parse::<u64>().ok().filter(|&n| n > 0);
    set_opt(&mut obj, "maxTokens", max_t.map(|n| json!(n)));
    obj.insert("reasoning".into(), json!(d.reasoning));
    let resolved = if d.thinking_custom {
        d.thinking_map.clone()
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
    Ok(ModelSave {
        provider_key: d.provider_key.clone(),
        index: d.index,
        model: Value::Object(obj),
    })
}

pub(super) fn apply_provider_save(doc: &mut Value, save: super::provider_dialog::ProviderSave) {
    let map = doc
        .as_object_mut()
        .expect("models root")
        .entry("providers")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .expect("providers");
    let mut existing = save
        .original_key
        .as_deref()
        .and_then(|old| map.remove(old))
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    for field in ["name", "apiKey"] {
        existing.remove(field);
    }
    for (k, v) in save.patch {
        existing.insert(k, v);
    }
    existing.entry("models").or_insert_with(|| json!([]));
    map.insert(save.key, Value::Object(existing));
}
