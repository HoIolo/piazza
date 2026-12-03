use serde::{Deserialize, Serialize};

pub const QUESTIONNAIRE_MARKER: &str = "piazza:questions:";

#[derive(Default)]
pub struct QuestionDraft {
    pub selected: Vec<String>,
    pub custom: String,
}

#[derive(Default)]
pub struct QuestionnaireState {
    pub request_id: String,
    pub index: usize,
    pub cursor: Option<usize>,
    pub drafts: Vec<QuestionDraft>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionOption {
    pub label: String,
    pub description: Option<String>,
    pub recommended: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub question: String,
    pub header: Option<String>,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct QuestionAnswer {
    pub index: usize,
    pub selected: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom: Option<String>,
}

/// Exact port of React `src/shared/utils/questionnaire.ts`: parses `piazza:questions:[...]`.
pub fn parse_questionnaire(title: &str) -> Option<Vec<Question>> {
    let raw = title.strip_prefix(QUESTIONNAIRE_MARKER)?;
    let parsed: serde_json::Value = serde_json::from_str(raw).ok()?;
    let arr = parsed.as_array()?;
    let mut questions = Vec::new();
    for item in arr {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let Some(question) = obj.get("question").and_then(|v| v.as_str()) else {
            continue;
        };
        let header = obj
            .get("header")
            .and_then(|v| v.as_str())
            .map(str::to_owned);
        let multi_select = obj.get("multiSelect").and_then(|v| v.as_bool()) == Some(true);
        let mut options = Vec::new();
        if let Some(opts) = obj.get("options").and_then(|v| v.as_array()) {
            for opt in opts {
                if let Some(label) = opt.as_str() {
                    options.push(QuestionOption {
                        label: label.to_owned(),
                        description: None,
                        recommended: false,
                    });
                } else if let Some(o) = opt.as_object()
                    && let Some(label) = o.get("label").and_then(|v| v.as_str())
                {
                    options.push(QuestionOption {
                        label: label.to_owned(),
                        description: o
                            .get("description")
                            .and_then(|v| v.as_str())
                            .map(str::to_owned),
                        recommended: o.get("recommended").and_then(|v| v.as_bool()) == Some(true),
                    });
                }
            }
        }
        questions.push(Question {
            question: question.to_owned(),
            header,
            options,
            multi_select,
        });
    }
    (!questions.is_empty()).then_some(questions)
}

pub fn encode_answers(answers: &[QuestionAnswer]) -> String {
    serde_json::json!({ "piazza": "answers", "answers": answers }).to_string()
}
