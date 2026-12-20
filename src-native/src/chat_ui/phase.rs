use serde::Deserialize;
use serde_json::Value;

use super::types::MessageSegment;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "Option<String>")]
pub enum MessagePhase {
    #[default]
    Unspecified,
    Commentary,
    PartialAnswer,
    FinalAnswer,
}

impl From<Option<String>> for MessagePhase {
    fn from(value: Option<String>) -> Self {
        value.as_deref().map(Self::parse).unwrap_or_default()
    }
}

impl MessagePhase {
    pub fn from_block(block: &Value, message: &Value) -> Self {
        [&block["phase"], &message["phase"], &block["textSignature"]]
            .into_iter()
            .find_map(Value::as_str)
            .map(Self::parse)
            .unwrap_or_default()
    }

    fn parse(raw: &str) -> Self {
        // Pi Responses stores the original phase alongside the item id in a v1 signature.
        let signature;
        let phase = if raw.starts_with('{') && raw.len() <= 1024 {
            let Ok(value) = serde_json::from_str::<Value>(raw) else {
                return Self::Unspecified;
            };
            signature = value;
            if signature["v"] != 1 || !signature["id"].is_string() {
                return Self::Unspecified;
            }
            signature["phase"].as_str().unwrap_or_default()
        } else {
            raw
        };
        match phase {
            "commentary" => Self::Commentary,
            "partial_answer" => Self::PartialAnswer,
            "final_answer" => Self::FinalAnswer,
            _ => Self::Unspecified,
        }
    }
}

// Apply only to display segments. The provider's original transcript stays untouched.
pub fn classify(segments: &mut [MessageSegment], stop: Option<&str>, intermediate: bool) {
    let mut in_progress = intermediate || stop == Some("toolUse");
    for seg in segments.iter_mut().rev() {
        if seg.kind == "toolCall" {
            in_progress = true;
        } else if seg.kind == "text" && seg.phase == MessagePhase::Unspecified {
            seg.phase = if in_progress {
                MessagePhase::Commentary
            } else if stop == Some("stop") {
                MessagePhase::FinalAnswer
            } else {
                MessagePhase::Unspecified
            };
        }
    }
}

pub fn joined_text(segments: &[MessageSegment]) -> String {
    segments
        .iter()
        .filter(|s| s.kind == "text")
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn only_updates(segments: &[MessageSegment]) -> bool {
    segments
        .iter()
        .all(|seg| seg.kind == "text" && (seg.text.trim().is_empty() || is_process(seg)))
}

pub fn is_process(seg: &MessageSegment) -> bool {
    seg.kind == "toolCall"
        || (seg.kind == "text"
            && !seg.text.trim().is_empty()
            && matches!(
                seg.phase,
                MessagePhase::Commentary | MessagePhase::PartialAnswer
            ))
}
