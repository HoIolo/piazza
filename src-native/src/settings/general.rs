use serde_json::{Value, json};

use crate::config;

pub(super) fn set_setting(key: &str, value: Value) -> Result<(), String> {
    set_settings(json!({ (key): value }))
}

pub(super) fn set_settings(patch: Value) -> Result<(), String> {
    let path = config::settings_path()?;
    let current = config::read_json(&path)?;
    if !current.is_object() {
        return Err("settings.json 须为 JSON 对象。".into());
    }
    config::write_json(&path, &config::merge_top_level(&current, &patch))
}

pub(super) fn read_settings() -> Value {
    config::settings_path()
        .and_then(|path| config::read_json(&path))
        .unwrap_or_else(|_| json!({}))
}
