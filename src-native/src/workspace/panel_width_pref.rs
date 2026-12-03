use crate::config;
const PREF: &str = "workspacePanelWidth";

pub(super) fn load() -> Option<f32> {
    config::settings_path()
        .and_then(|path| config::read_json(&path))
        .ok()
        .and_then(|value| value[PREF].as_f64())
        .map(|width| width as f32)
        .filter(|width| width.is_finite() && *width > 0.0)
}

pub(super) fn save(preferred: Option<f32>) -> Result<(), String> {
    config::settings_path().and_then(|path| {
        let mut settings = config::read_json(&path)?;
        let fields = settings
            .as_object_mut()
            .ok_or("settings.json 须为 JSON 对象")?;
        if let Some(width) = preferred {
            fields.insert(PREF.into(), serde_json::json!(width));
        } else {
            fields.remove(PREF);
        }
        config::write_json(&path, &settings)
    })
}
