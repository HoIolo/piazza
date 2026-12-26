use std::{collections::HashMap, path::Path};

use serde_json::{Map, Value, json};

use crate::config;

pub const CHOICES: [(u64, &str); 3] = [(200_000, "200k"), (500_000, "500k"), (1_000_000, "1M")];
pub const SYNC_COMMAND: &str = "piazza-sync-context-window";
pub const SYNC_REQUEST_ID: &str = "piazza_sync_context_window";

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    pub provider: String,
    pub model_id: String,
    pub context_window: u64,
    pub enabled: bool,
    pub reserve_tokens: u64,
}

impl Policy {
    pub fn threshold(&self) -> Option<u64> {
        self.enabled
            .then(|| self.context_window.saturating_sub(self.reserve_tokens))
    }
}

pub fn model_key(provider: &str, model_id: &str) -> String {
    format!("{provider}/{model_id}")
}

pub fn read_saved_windows() -> HashMap<String, u64> {
    let settings = config::settings_path()
        .and_then(|p| config::read_json(&p))
        .unwrap_or_default();
    let models = config::models_path()
        .and_then(|p| config::read_json(&p))
        .unwrap_or_default();
    resolve_windows(&settings, &models)
}

pub fn resolve_windows(settings: &Value, models: &Value) -> HashMap<String, u64> {
    let mut map = HashMap::new();
    if let Some(providers) = models["providers"].as_object() {
        for (provider, cfg) in providers {
            for m in cfg["models"].as_array().into_iter().flatten() {
                if let (Some(id), Some(w)) = (m["id"].as_str(), m["contextWindow"].as_u64())
                    && w > 0
                {
                    map.insert(model_key(provider, id), w);
                }
            }
        }
    }
    if let Some(saved) = settings["modelContextWindows"].as_object() {
        for (k, v) in saved {
            if let Some(w) = v.as_u64().filter(|&w| w > 0) {
                map.insert(k.clone(), w);
            }
        }
    }
    map
}

pub fn persist(provider: &str, model_id: &str, window: u64) -> Result<(), String> {
    let (sp, mp) = (config::settings_path()?, config::models_path()?);
    persist_to_paths(&sp, &mp, provider, model_id, window)
}

pub fn persist_to_paths(
    settings_path: &Path,
    models_path: &Path,
    provider: &str,
    model_id: &str,
    window: u64,
) -> Result<(), String> {
    let key = model_key(provider, model_id);
    let reserve = ((window as f64) * 0.2).round() as u64;
    let sbuf = settings_path.to_path_buf();
    let orig = config::read_json(&sbuf)?;
    let mut comp = orig["compaction"].as_object().cloned().unwrap_or_default();
    let mut ovs = comp
        .get("modelOverrides")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut mov = ovs
        .get(&key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    mov.insert("reserveTokens".into(), json!(reserve));
    ovs.insert(key.clone(), Value::Object(mov));
    // Picking one model's window must not change the default for all others.
    comp.entry("enabled").or_insert(json!(true));
    comp.insert("modelOverrides".into(), Value::Object(ovs));

    let mut wins = orig["modelContextWindows"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    wins.insert(key, json!(window));
    let patch = Map::from_iter([
        ("compaction".into(), Value::Object(comp)),
        ("modelContextWindows".into(), Value::Object(wins)),
    ]);
    config::write_json(
        &sbuf,
        &config::merge_top_level(&orig, &Value::Object(patch)),
    )?;
    let mbuf = models_path.to_path_buf();
    let mut models = config::read_json(&mbuf)?;
    if patch_provider_model(&mut models, provider, model_id, window) {
        config::write_json(&mbuf, &models)?;
    }
    Ok(())
}

pub fn sync_command() -> Value {
    json!({ "type": "prompt", "id": SYNC_REQUEST_ID, "message": format!("/{SYNC_COMMAND}") })
}

#[cfg(test)]
#[test]
fn saving_one_window_preserves_global_policy_and_other_overrides() {
    let tmp = tempfile::tempdir().unwrap();
    let settings = tmp.path().join("settings.json");
    let models = tmp.path().join("models.json");
    std::fs::write(
        &settings,
        json!({
            "compaction": { "enabled":false, "reserveTokens":100000, "keepRecentTokens":8000,
                "modelOverrides":{"old/model":{"reserveTokens":55000}} },
            "modelContextWindows":{"old/model":275000}
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(&models, "{}").unwrap();
    persist_to_paths(&settings, &models, "openai", "new", 272000).unwrap();
    let stored = config::read_json(&settings).unwrap();
    let comp = &stored["compaction"];
    assert_eq!(comp["enabled"], false);
    assert_eq!(comp["reserveTokens"], 100000);
    assert_eq!(comp["keepRecentTokens"], 8000);
    assert_eq!(comp["modelOverrides"]["old/model"]["reserveTokens"], 55000);
    assert_eq!(comp["modelOverrides"]["openai/new"]["reserveTokens"], 54400);
    assert_eq!(resolve_windows(&stored, &Value::Null)["openai/new"], 272000);
    assert_eq!(resolve_windows(&stored, &Value::Null)["old/model"], 275000);
    assert_eq!(std::fs::read_to_string(models).unwrap(), "{}");
}

fn patch_provider_model(models: &mut Value, provider: &str, model_id: &str, window: u64) -> bool {
    let Some(list) = models["providers"][provider]["models"].as_array_mut() else {
        return false;
    };
    let Some(target) = list.iter_mut().find(|m| m["id"].as_str() == Some(model_id)) else {
        return false;
    };
    if let Some(map) = target.as_object_mut() {
        map.insert("contextWindow".into(), json!(window));
        return true;
    }
    false
}
