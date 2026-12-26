use super::{model_discovery::Discovery, model_order, model_sync::CatalogSync};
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
    #[serde(default)]
    pub configured: bool,
    pub methods: Vec<Method>,
    #[serde(default, deserialize_with = "ordered_catalog")]
    pub catalog: Vec<CatalogModel>,
}

fn ordered_catalog<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<CatalogModel>, D::Error> {
    let mut models = Vec::<CatalogModel>::deserialize(d)?;
    models.sort_by_cached_key(|m| model_order::rank(&m.id));
    Ok(models)
}

#[derive(Deserialize, PartialEq)]
pub(super) struct CatalogModel {
    pub id: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Deserialize)]
pub(super) struct Method {
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
}

#[derive(Default)]
pub(super) struct AccountsRpc {
    pub sync: CatalogSync,
    pub discovery: Discovery,
    pub worker: Option<Worker>,
    pub providers: Vec<Provider>,
    pub notice: Value,
    pub prompt: Value,
    pub answer: String,
    pub busy: bool,
    pub loaded: bool,
    pub refreshing: bool,
    pub cancelling: bool,
    pub error: Option<String>,
}

impl AccountsRpc {
    pub(super) fn start_if_needed(&mut self, waker: cpui::Waker) {
        if !self.loaded && self.worker.is_none() && self.error.is_none() {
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
                } if command == "refresh_catalog" => {
                    self.receive_catalog(result);
                }
                Event::Response {
                    id,
                    command,
                    result,
                } if command == "discover_models" => {
                    self.discovery.receive(id.as_deref(), result);
                }
                Event::Response {
                    command, result, ..
                } => {
                    (self.busy, self.prompt, self.refreshing) = (false, Value::Null, false);
                    self.answer.clear();
                    match result.and_then(|d| serde_json::from_value(d).map_err(|e| e.to_string()))
                    {
                        Ok(providers) => {
                            let first = !self.loaded;
                            self.providers = providers;
                            self.loaded = true;
                            self.error = None;
                            changed |=
                                matches!(command.as_str(), "account_login" | "account_logout");
                            if first {
                                self.request_catalog(false);
                            }
                        }
                        Err(error) if !self.cancelling => self.error = Some(error),
                        Err(_) => self.error = None,
                    }
                    self.cancelling = false;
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
                    self.sync.loading = false;
                    self.refreshing = false;
                    self.discovery.disconnected();
                    (self.error, self.busy, self.worker) = (Some(error), false, None);
                    self.answer.clear();
                    self.prompt = Value::Null;
                    self.cancelling = false;
                }
                _ => {}
            }
        }
        self.check_catalog_if_due();
        changed
    }

    pub(super) fn send(&mut self, mut command: Value) {
        if command.get("id").is_none() {
            command["id"] = json!("native-account");
        }
        let start = matches!(
            command["type"].as_str(),
            Some("account_login" | "account_logout")
        );
        let cancel = command["type"] == "account_cancel";
        let background = matches!(
            command["type"].as_str(),
            Some("refresh_catalog" | "discover_models" | "cancel_discovery")
        );
        if let Some(worker) = &self.worker {
            match worker.send(command) {
                Ok(()) => {
                    if !background {
                        self.error = None;
                    }
                    self.busy |= start;
                    self.cancelling |= cancel;
                }
                Err(error) => {
                    self.sync.loading = false;
                    self.discovery.disconnected();
                    self.error = Some(error);
                    self.busy = false;
                    self.refreshing = false;
                    self.worker = None;
                    self.answer.clear();
                }
            }
        }
    }
}
