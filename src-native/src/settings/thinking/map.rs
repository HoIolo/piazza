use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

pub const LEVELS: [&str; 7] = ["off", "minimal", "low", "medium", "high", "xhigh", "max"];
pub type LevelMap = BTreeMap<String, Option<String>>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LevelState {
    On,
    Off,
    Default,
}

pub fn label(level: &str) -> &'static str {
    match level {
        "off" => "关闭",
        "minimal" => "最低",
        "low" => "低",
        "medium" => "中",
        "high" => "高",
        "xhigh" => "极高",
        "max" => "最高",
        _ => "",
    }
}

pub fn is_extended(level: &str) -> bool {
    matches!(level, "xhigh" | "max")
}

pub fn is_available(level: &str, map: Option<&LevelMap>) -> bool {
    if level == "off" {
        return false;
    }
    match map.and_then(|m| m.get(level)) {
        Some(None) => false,
        Some(Some(_)) => true,
        None => !is_extended(level),
    }
}

pub fn supports_off(map: Option<&LevelMap>) -> bool {
    !matches!(map.and_then(|m| m.get("off")), Some(None))
}

pub fn state_of(level: &str, map: Option<&LevelMap>) -> LevelState {
    match map.and_then(|m| m.get(level)) {
        Some(None) => LevelState::Off,
        Some(Some(_)) => LevelState::On,
        None => LevelState::Default,
    }
}

pub fn toggle(level: &str, map: Option<&LevelMap>) -> Option<LevelMap> {
    let mut next = map.cloned().unwrap_or_default();
    if state_of(level, map) == LevelState::Off {
        if is_extended(level) {
            next.insert(level.to_owned(), Some(level.to_owned()));
        } else {
            next.remove(level);
        }
    } else {
        next.insert(level.to_owned(), None);
    }
    (!next.is_empty()).then_some(next)
}

pub fn raw_text(map: Option<&LevelMap>) -> String {
    let Some(map) = map else { return String::new() };
    LEVELS
        .iter()
        .filter_map(|&l| {
            map.get(l)
                .map(|v| format!("{l}={}", v.as_deref().unwrap_or("null")))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn valid_raw(text: &str) -> bool {
    if text.trim().is_empty() {
        return true;
    }
    let mut seen = std::collections::BTreeSet::new();
    text.split(',').all(|entry| {
        let Some((level, value)) = entry.split_once('=') else {
            return false;
        };
        let level = level.trim();
        LEVELS.contains(&level) && seen.insert(level) && !value.trim().is_empty()
    })
}

pub fn parse_raw(text: &str) -> Option<LevelMap> {
    let mut map = LevelMap::new();
    for part in text.split(',') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if LEVELS.contains(&k) {
            let val = (!v.is_empty() && v != "null").then(|| v.to_owned());
            map.insert(k.to_owned(), val);
        }
    }
    (!map.is_empty()).then_some(map)
}

pub fn from_json(v: Option<&Value>) -> Option<LevelMap> {
    let obj = v?.as_object()?;
    let mut map = LevelMap::new();
    for (k, val) in obj {
        if LEVELS.contains(&k.as_str()) {
            map.insert(k.clone(), val.as_str().map(str::to_owned));
        }
    }
    Some(map)
}

pub fn to_json(map: &LevelMap) -> Value {
    let mut obj = Map::new();
    for (k, v) in map {
        obj.insert(k.clone(), v.as_deref().map_or(Value::Null, |s| json!(s)));
    }
    Value::Object(obj)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::thinking::presets::match_preset;

    #[test]
    fn matches_presets_and_toggles_extended_levels() {
        assert!(valid_raw("high=high, xhigh=null"));
        assert!(!valid_raw("high=high, high=null"));
        assert!(!valid_raw("typo=medium"));
        let (name, map) = match_preset("DeepSeek Flash").expect("deepseek preset");
        assert_eq!(name, "DeepSeek");
        assert!(is_available("low", Some(&map)));
        assert!(is_available("high", Some(&map)));
        assert!(!is_available("medium", Some(&map)));
        assert!(!is_available("xhigh", Some(&map)));

        let next = toggle("xhigh", Some(&map)).unwrap();
        assert!(is_available("xhigh", Some(&next)));
        assert_eq!(parse_raw(&raw_text(Some(&next))), Some(next));
    }
}
