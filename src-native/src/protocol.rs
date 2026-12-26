use std::fmt;

use serde::Deserialize;
use serde_json::{Value, json};

#[cfg(test)]
pub use crate::chat_ui::types::ToolSummary;
pub use crate::chat_ui::types::{
    Message, ToolDetailsMeta, ToolExec, extract_details_meta, extract_result_text,
    summarize_args_value,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Model {
    pub provider: String,
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "contextWindow")]
    pub context_window: u64,
}

impl Model {
    pub fn display_name(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }
}

impl fmt::Display for Model {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(output, "{} · {}", self.display_name(), self.provider)
    }
}

#[derive(Debug, Deserialize)]
pub struct History {
    pub messages: Vec<Message>,
    pub revision: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionState {
    pub model: Option<Model>,
    pub session_file: Option<String>,
    pub session_name: Option<String>,
    #[serde(default)]
    pub thinking_level: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Models {
    pub models: Vec<Model>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct PiCommand {
    pub name: String,
    pub description: String,
    pub source: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Request {
    pub id: String,
    pub method: String,
    pub title: String,
    pub message: String,
    pub options: Vec<String>,
    pub placeholder: String,
    pub prefill: String,
}

impl Request {
    pub fn answer(&self, answer: Answer) -> Value {
        let mut res = json!({ "type": "extension_ui_response", "id": self.id });
        match answer {
            Answer::Value(value) => res["value"] = json!(value),
            Answer::Confirm(confirmed) => res["confirmed"] = json!(confirmed),
            Answer::Cancel => res["cancelled"] = json!(true),
        }
        res
    }
}

pub enum Answer {
    Value(String),
    Confirm(bool),
    Cancel,
}

pub enum Event {
    Response {
        id: Option<String>,
        command: String,
        result: Result<Value, String>,
    },
    AgentStart,
    AssistantStart,
    AssistantEnd(Message),
    UserEnd(Message),
    SessionInfoChanged(Option<String>),
    QueueUpdate {
        follow_up: Vec<String>,
    },
    CompactionStart,
    CompactionEnd(Option<String>),
    Text(String),
    ThinkingStart,
    Thinking(String),
    ThinkingEnd,
    ToolStart(ToolExec),
    ToolUpdate {
        id: String,
        output: String,
        meta: ToolDetailsMeta,
    },
    ToolEnd {
        id: String,
        images: Vec<crate::chat_ui::types::MessageImage>,
        output: String,
        is_error: bool,
        meta: ToolDetailsMeta,
    },
    MessageError(String),
    Settled {
        aborted: bool,
    },
    Request(Request),
    Closed(String),
    Account(Value),
    SwarmView(Option<crate::swarm::SwarmView>),
}

pub fn parse(line: &str) -> Option<Event> {
    crate::chat_ui::rpc::parse_event(line)
}

pub fn command(kind: &str) -> Value {
    json!({ "type": kind, "id": kind })
}

pub fn history() -> Value {
    json!({ "type": "get_native_history", "id": "get_native_history", "all": true,
        "imageBudgetBytes": crate::history_images::INLINE_BYTES })
}
