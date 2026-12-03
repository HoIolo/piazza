use serde_json::{Map, Value, json};

pub(super) struct McpSave {
    pub previous_name: Option<String>,
    pub name: String,
    pub entry: Value,
}

#[derive(Default)]
pub(super) struct McpDraft {
    pub previous_name: Option<String>,
    pub name: String,
    pub transport: String,
    pub command: String,
    pub args: String,
    pub env: String,
    pub url: String,
    pub headers: String,
    pub description: String,
    pub enabled: bool,
}

impl McpDraft {
    pub(super) fn fresh() -> Self {
        Self {
            transport: "stdio".into(),
            enabled: true,
            ..Self::default()
        }
    }

    pub(super) fn from_entry(name: &str, cfg: &Value) -> Self {
        let is_http = cfg["url"].as_str().is_some_and(|s| !s.is_empty())
            && cfg["command"].as_str().is_none_or(str::is_empty);
        let args = cfg["args"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        Self {
            previous_name: Some(name.to_owned()),
            name: name.to_owned(),
            transport: if is_http { "http" } else { "stdio" }.into(),
            command: cfg["command"].as_str().unwrap_or("").to_owned(),
            args,
            env: format_kv(&cfg["env"]),
            url: cfg["url"].as_str().unwrap_or("").to_owned(),
            headers: format_kv(&cfg["headers"]),
            description: cfg["description"].as_str().unwrap_or("").to_owned(),
            enabled: cfg["enabled"].as_bool().unwrap_or(true)
                && !cfg["disabled"].as_bool().unwrap_or(false),
        }
    }
}

pub(super) fn build_save(d: &McpDraft, doc: &Value) -> Result<McpSave, String> {
    let name = d.name.trim().to_owned();
    if name.is_empty() {
        return Err("服务器名称不能为空".into());
    }
    let exists = doc["mcpServers"]
        .as_object()
        .is_some_and(|m| m.contains_key(&name));
    if d.previous_name.as_deref() != Some(name.as_str()) && exists {
        return Err(format!("服务器「{name}」已存在"));
    }
    let mut obj = Map::new();
    obj.insert("enabled".into(), json!(d.enabled));
    if !d.description.trim().is_empty() {
        obj.insert("description".into(), json!(d.description.trim()));
    }
    if d.transport == "http" {
        let url = d.url.trim();
        if url.is_empty() {
            return Err("服务 URL 不能为空".into());
        }
        obj.insert("url".into(), json!(url));
        if let Some(h) = parse_kv(&d.headers) {
            obj.insert("headers".into(), h);
        }
    } else {
        let cmd = d.command.trim();
        if cmd.is_empty() {
            return Err("启动命令不能为空".into());
        }
        obj.insert("command".into(), json!(cmd));
        let args: Vec<&str> = d.args.split_whitespace().collect();
        if !args.is_empty() {
            obj.insert("args".into(), json!(args));
        }
        if let Some(env) = parse_kv(&d.env) {
            obj.insert("env".into(), env);
        }
    }
    Ok(McpSave {
        previous_name: d.previous_name.clone(),
        name,
        entry: Value::Object(obj),
    })
}

pub(super) fn apply_save(doc: &mut Value, save: McpSave) {
    let map = doc
        .as_object_mut()
        .expect("object")
        .entry("mcpServers")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .expect("mcpServers object");
    if save.previous_name.as_deref() != Some(save.name.as_str())
        && let Some(prev) = &save.previous_name
    {
        map.remove(prev);
    }
    map.insert(save.name, save.entry);
}

pub(super) fn format_kv(v: &Value) -> String {
    v.as_object()
        .map(|m| {
            m.iter()
                .map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or("")))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

fn parse_kv(raw: &str) -> Option<Value> {
    let mut map = Map::new();
    for line in raw.lines() {
        if let Some((k, v)) = line.split_once('=')
            && !k.trim().is_empty()
        {
            map.insert(k.trim().to_owned(), json!(v.trim()));
        }
    }
    (!map.is_empty()).then_some(Value::Object(map))
}
