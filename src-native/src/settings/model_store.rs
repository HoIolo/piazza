use std::path::PathBuf;

use serde_json::{Value, json};

use super::model_draft::{ModelDraft, build_save};
use crate::config;

pub(super) fn load() -> Result<Value, String> {
    let doc = config::read_json(&config::models_path()?)?;
    validate(&doc)?;
    Ok(doc)
}

fn validate(doc: &Value) -> Result<(), String> {
    if !doc.is_object() {
        return Err("models.json 须为 JSON 对象".into());
    }
    if let Some(providers) = doc.get("providers") {
        for (key, cfg) in providers.as_object().ok_or("providers 须为 JSON 对象")? {
            if !cfg.is_object() {
                return Err(format!("服务商「{key}」的配置须为 JSON 对象"));
            }
            if let Some(models) = cfg.get("models")
                && !models
                    .as_array()
                    .is_some_and(|a| a.iter().all(Value::is_object))
            {
                return Err(format!("服务商「{key}」的 models 须为对象数组"));
            }
        }
    }
    Ok(())
}

pub(super) fn commit(
    doc: &mut Value,
    edit: impl FnOnce(&mut Value) -> Result<(), String>,
) -> Result<(), String> {
    commit_at(&config::models_path()?, doc, edit)
}

fn commit_at(
    path: &PathBuf,
    doc: &mut Value,
    edit: impl FnOnce(&mut Value) -> Result<(), String>,
) -> Result<(), String> {
    let mut next = doc.clone();
    edit(&mut next)?;
    validate(&next)?;
    if config::read_json(path)? != *doc {
        return Err("models.json 已在其他地方修改。请取消编辑，重新加载后再试。".into());
    }
    config::write_json(path, &next)?;
    *doc = next;
    Ok(())
}

pub(super) fn save_model(doc: &mut Value, draft: &ModelDraft) -> Result<(), String> {
    let model = build_save(draft, doc)?;
    let cfg = doc["providers"]
        .get_mut(&draft.provider_key)
        .and_then(Value::as_object_mut)
        .ok_or("找不到对应的服务商")?;
    let models = cfg
        .entry("models")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or("models 须为数组")?;
    if let Some(i) = draft.index {
        *models.get_mut(i).ok_or("找不到要编辑的模型")? = model;
    } else {
        models.push(model);
    }
    Ok(())
}

pub(super) fn remove(doc: &mut Value, key: &str, index: Option<usize>) -> Result<(), String> {
    let providers = doc["providers"].as_object_mut().ok_or("服务商列表为空")?;
    if let Some(i) = index {
        let models = providers
            .get_mut(key)
            .and_then(|p| p.get_mut("models"))
            .and_then(Value::as_array_mut)
            .filter(|a| i < a.len())
            .ok_or("找不到要删除的模型")?;
        models.remove(i);
    } else {
        providers.remove(key).ok_or("找不到要删除的服务商")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_are_atomic_and_preserve_unmanaged_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("models.json");
        let mut doc = json!({"providers":{"p":{"headers":{"X":"a"},"api":"openai-responses"}}});
        config::write_json(&path, &doc).unwrap();
        let mut d = ModelDraft::new("p");
        d.id = "new".into();
        commit_at(&path, &mut doc, |next| save_model(next, &d)).unwrap();
        assert_eq!(doc["providers"]["p"]["models"][0]["id"], "new");
        assert_eq!(doc["providers"]["p"]["headers"]["X"], "a");
        let saved = doc.clone();
        assert!(commit_at(&path, &mut doc, |next| save_model(next, &d)).is_err());
        assert_eq!(doc, saved);
        assert_eq!(config::read_json(&path).unwrap(), saved);
        config::write_json(&path, &json!({"providers":{}})).unwrap();
        assert!(commit_at(&path, &mut doc, |next| remove(next, "p", None)).is_err());
        assert_eq!(doc, saved);
        assert_eq!(config::read_json(&path).unwrap(), json!({"providers":{}}));
    }

    #[test]
    fn rejects_malformed_config_and_invalid_limits() {
        for invalid in [
            json!([]),
            json!({"providers":[]}),
            json!({"providers":{"p":{"models":1}}}),
        ] {
            assert!(validate(&invalid).is_err());
        }
        let mut d = ModelDraft::new("demo");
        d.id = "example".into();
        d.ctx_mode = "custom".into();
        for invalid in ["", "-20", "0", "128k"] {
            d.ctx_custom = invalid.into();
            assert!(build_save(&d, &Value::Null).is_err());
        }
        d.ctx_custom = "8192".into();
        d.max_tokens = "bad".into();
        assert!(build_save(&d, &Value::Null).is_err());
        d.max_tokens = "2048".into();
        assert_eq!(build_save(&d, &Value::Null).unwrap()["contextWindow"], 8192);
    }
}
