use super::map::LevelMap;

pub fn match_preset(model_id: &str) -> Option<(&'static str, LevelMap)> {
    let id = model_id.trim().to_ascii_lowercase();
    if id.is_empty() {
        return None;
    }
    let hit: (&str, &[(&str, Option<&str>)]) =
        if id.starts_with('o') && id.as_bytes().get(1).is_some_and(u8::is_ascii_digit) {
            (
                "o 系列",
                &[("minimal", None), ("xhigh", None), ("max", None)],
            )
        } else if id.starts_with("gpt-5.")
            && id
                .as_bytes()
                .get(6)
                .is_some_and(|b| matches!(b, b'2'..=b'9'))
        {
            (
                "GPT-5.2 及以后",
                &[("minimal", None), ("off", Some("none")), ("max", None)],
            )
        } else if id == "gpt-5"
            || id == "gpt-5.1"
            || id.starts_with("gpt-5-")
            || id.starts_with("gpt-5.1-")
        {
            (
                "GPT-5 / 5.1",
                &[("minimal", None), ("xhigh", None), ("max", None)],
            )
        } else if id.starts_with("gpt-5") {
            (
                "GPT-5 早期版本",
                &[("minimal", Some("minimal")), ("xhigh", None), ("max", None)],
            )
        } else if is_claude_5(&id) {
            ("Claude Opus / Sonnet 5", &[("minimal", None)])
        } else if id.starts_with("claude-") {
            (
                "Claude 4.x 及更早",
                &[("minimal", None), ("xhigh", None), ("max", None)],
            )
        } else if id.starts_with("gemini-") {
            (
                "Gemini",
                &[("minimal", None), ("xhigh", None), ("max", None)],
            )
        } else if id.starts_with("deepseek-v4") {
            (
                "DeepSeek V4",
                &[("minimal", None), ("medium", None), ("xhigh", None)],
            )
        } else if id.starts_with("deepseek") {
            (
                "DeepSeek",
                &[("minimal", None), ("medium", None), ("xhigh", None)],
            )
        } else if id.starts_with("glm-5.")
            && id
                .as_bytes()
                .get(6)
                .is_some_and(|b| matches!(b, b'3'..=b'9'))
        {
            (
                "GLM 5.3 及以后",
                &[("minimal", None), ("medium", None), ("xhigh", None)],
            )
        } else if id.starts_with("glm-") {
            (
                "GLM",
                &[
                    ("minimal", None),
                    ("low", None),
                    ("medium", None),
                    ("off", Some("none")),
                    ("xhigh", None),
                ],
            )
        } else if id.starts_with("kimi-k3") {
            (
                "Kimi K3",
                &[("minimal", None), ("medium", None), ("xhigh", None)],
            )
        } else if id.starts_with("qwen") {
            ("Qwen", &[("minimal", None), ("high", None), ("max", None)])
        } else if id.starts_with("grok-") {
            ("Grok", &[("minimal", None), ("max", None)])
        } else if id.starts_with("mistral-") || id.starts_with("magistral-") {
            (
                "Mistral",
                &[("minimal", None), ("xhigh", None), ("max", None)],
            )
        } else {
            return None;
        };
    let map = hit
        .1
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.map(str::to_owned)))
        .collect();
    Some((hit.0, map))
}

fn is_claude_5(id: &str) -> bool {
    let rest = id
        .strip_prefix("claude-opus-5")
        .or_else(|| id.strip_prefix("claude-sonnet-5"));
    let Some(rest) = rest else { return false };
    let rest = rest
        .strip_prefix('.')
        .map_or(rest, |s| s.trim_start_matches(|c: char| c.is_ascii_digit()));
    rest.is_empty() || rest.starts_with('-')
}
