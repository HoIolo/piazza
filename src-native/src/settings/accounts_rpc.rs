use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    protocol::{self, Event},
    worker::Worker,
};

#[derive(Deserialize)]
pub(super) struct Provider {
    pub id: String,
    pub name: String,
    pub stored: Option<String>,
    pub methods: Vec<Method>,
}

#[derive(Deserialize)]
pub(super) struct Method {
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
}

#[derive(Default)]
pub(super) struct AccountsRpc {
    pub worker: Option<Worker>,
    pub providers: Vec<Provider>,
    pub notice: Value,
    pub prompt: Value,
    pub answer: String,
    pub busy: bool,
    pub error: Option<String>,
}

impl AccountsRpc {
    pub(super) fn start_if_needed(&mut self, waker: cpui::Waker) {
        if self.worker.is_none() && self.error.is_none() {
            match Worker::start_accounts(waker) {
                Ok(worker) => {
                    self.worker = Some(worker);
                    self.send(protocol::command("list_accounts"));
                }
                Err(error) => self.error = Some(error),
            }
        }
    }

    pub(super) fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Some(event) = self.worker.as_ref().and_then(Worker::next) {
            match event {
                Event::Response {
                    command, result, ..
                } => {
                    (self.busy, self.prompt) = (false, Value::Null);
                    self.answer.clear();
                    match result.and_then(|d| serde_json::from_value(d).map_err(|e| e.to_string()))
                    {
                        Ok(providers) => {
                            self.providers = providers;
                            changed |=
                                matches!(command.as_str(), "account_login" | "account_logout");
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                Event::Account(mut frame) => match frame["type"].as_str() {
                    Some("account_notice") => self.notice = frame["notice"].take(),
                    Some("account_prompt") => {
                        self.prompt = frame;
                        self.answer.clear();
                    }
                    Some("account_prompt_closed") => {
                        self.prompt = Value::Null;
                        self.answer.clear();
                    }
                    _ => {}
                },
                Event::Closed(error) => {
                    (self.error, self.busy, self.worker) = (Some(error), false, None);
                }
                _ => {}
            }
        }
        changed
    }

    pub(super) fn send(&mut self, mut command: Value) {
        if command.get("id").is_none() {
            command["id"] = json!("native-account");
        }
        let start = matches!(command["type"].as_str(), Some("account_login"));
        if let Some(worker) = &self.worker {
            match worker.send(command) {
                Ok(()) => {
                    self.error = None;
                    self.busy |= start;
                }
                Err(error) => self.error = Some(error),
            }
        }
    }
}
