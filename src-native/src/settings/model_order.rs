use std::cmp::Reverse;

/// Prefer current general-purpose versions within a provider. Model IDs are
/// version identifiers, not release dates. Keep vendor ordering for unknown IDs.
pub(crate) fn rank(id: &str) -> (u8, Reverse<u16>, Reverse<u16>, u8) {
    let id = id.rsplit('/').next().unwrap_or(id);
    let family = [
        ("gpt-", 0),
        ("claude-opus-", 0),
        ("claude-sonnet-", 1),
        ("claude-fable-", 0),
        ("claude-haiku-", 2),
        ("gemini-", 0),
        ("deepseek-v", 0),
        ("grok-", 0),
        ("kimi-k", 0),
    ];
    let other = (2, Reverse(0), Reverse(0), 0);
    let Some((version, variant)) = family
        .iter()
        .find_map(|(prefix, v)| id.strip_prefix(prefix).map(|s| (s, *v)))
    else {
        return other;
    };
    let mut parts = version.split(['-', '.']);
    let Some(major) = parts
        .next()
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|n| *n < 100)
    else {
        return other;
    };
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|n| *n < 100)
        .unwrap_or(0);
    let specialized = id.split('-').any(|p| {
        matches!(
            p,
            "healthcare" | "cyber" | "audio" | "realtime" | "customtools"
        ) || (p.len() >= 4 && p.bytes().all(|b| b.is_ascii_digit()))
    });
    let tier = if id.ends_with("-astra") || id.ends_with("-pro") {
        0
    } else if id.ends_with("-mini") || id.ends_with("-nano") || id.ends_with("-lite") {
        3
    } else {
        variant
    };
    (u8::from(specialized), Reverse(major), Reverse(minor), tier)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn favors_new_general_models_and_retains_unknown_order() {
        let mut list = [
            "chat-latest",
            "gpt-4",
            "gpt-6.3-astra-healthcare",
            "gpt-6.2-sol",
            "gpt-6.3-astra",
            "o1",
        ];
        list.sort_by_key(|id| rank(id));
        assert_eq!(&list[..2], &["gpt-6.3-astra", "gpt-6.2-sol"]);
        assert_eq!(&list[4..], &["chat-latest", "o1"]);
        assert!(rank("gpt-6.10-sol") < rank("gpt-6.9-sol"));
        assert!(rank("claude-opus-5-6") < rank("claude-haiku-5-5"));
        assert!(rank("gpt-6.3-astra-2026-12-18") > rank("gpt-6.3-astra"));
    }
}
