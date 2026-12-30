use serde_json::Value;

use crate::{
    chat::Chat,
    chat_ui::rpc,
    context_window,
    protocol::{Event, Models, PiCommand},
};

#[path = "chat_turn.rs"]
mod turn;

const HIDDEN_COMMANDS: [&str; 2] = ["piazza-resume-session", context_window::SYNC_COMMAND];
const UI_REQUESTS: [&str; 4] = ["select", "confirm", "input", "editor"];

impl Chat {
    pub(crate) fn handle(&mut self, event: Event) {
        self.touch_activity();
        if self.skip_superseded(&event) {
            return;
        }
        let Some(event) = rpc::apply_stream_event(self, event) else {
            return;
        };
        match event {
            Event::Response {
                id,
                command,
                result,
            } => self.handle_response(id.as_deref(), &command, result),
            Event::MessageError(error) => self.error = Some(error),
            Event::Settled { aborted } => self.finish_turn(aborted),
            Event::Request(req) if UI_REQUESTS.contains(&req.method.as_str()) => {
                self.requests.push_back(req);
                if self.requests.len() == 1 {
                    self.reset_request_text();
                }
            }
            Event::Closed(error) => self.closed(error),
            Event::SwarmView(view) => self.swarm.update(view),
            _ => {}
        }
    }

    fn handle_response(&mut self, id: Option<&str>, command: &str, result: Result<Value, String>) {
        if command == "get_native_image" {
            return self.history_images.receive(id, result);
        }
        if command == "get_context_policy" {
            if let Ok(data) = result
                && let Ok(policy) = serde_json::from_value::<context_window::Policy>(data)
                && self.model.as_ref().is_some_and(|m| {
                    policy.provider == m.provider && policy.model_id == m.id
                })
            {
                self.context_policy = Some(policy);
            }
            return;
        }
        if id == Some(context_window::SYNC_REQUEST_ID) {
            if let Err(error) = result {
                self.error = Some(error);
            } else {
                self.send(crate::protocol::command("get_context_policy"));
            }
            return;
        }
        let data = match result {
            Ok(data) => data,
            Err(error) => return self.command_failed(id, command, error),
        };
        let res = match command {
            "get_state" => serde_json::from_value(data).map(|s| self.update_state(s)),
            "get_available_models" | "refresh_models" => serde_json::from_value::<Models>(data)
                .map(|m| {
                    self.models = m.models.into_iter().map(|x| (Some(x.clone()), x)).collect();
                    self.choose_default_model();
                    if command == "refresh_models" {
                        self.sync_thinking_state();
                    }
                }),
            "get_available_thinking_levels" => {
                serde_json::from_value::<Vec<String>>(data["levels"].clone())
                    .map(|levels| self.thinking_levels = levels)
            }
            "get_commands" => serde_json::from_value::<Vec<PiCommand>>(data["commands"].clone())
                .map(|c| {
                    self.commands = c
                        .into_iter()
                        .filter(|x| {
                            !HIDDEN_COMMANDS.contains(&x.name.as_str())
                                && !x.name.ends_with("-rpc")
                                && !x.name.ends_with("_rpc")
                        })
                        .collect();
                }),
            "get_session_stats" => Ok(self.update_stats(&data)),
            "get_native_history" => self.handle_history(data),
            "set_model" => serde_json::from_value(data).map(|m| self.update_model(m)),
            "switch_session" | "new_session" => Ok(self.on_session_switched(&data)),
            "seed_from_session" => Ok(self.load_history()),
            "prompt" => Ok(self.accept_prompt(&data)),
            "steer" => {
                if data["disposition"].as_str() == Some("handled")
                    && let Some(req_id) = id
                {
                    self.ui.pending_steers.retain(|p| p.id != req_id);
                }
                Ok(())
            }
            "follow_up" => {
                if let Some(req_id) = id {
                    self.ui.pending_follow_ups.retain(|(k, _)| k != req_id);
                }
                Ok(())
            }
            "abort" => Ok(()),
            "rewind_before" => Ok(rpc::handle_rewind_response(self, &data)),
            "get_branch_fork_messages" => Ok(rpc::handle_fork_lookup(self, &data)),
            "fork" | "clone" => Ok(rpc::sync_forked(self, &data)),
            "export_html" => Ok(self.exported_html = data["path"].as_str().map(str::to_owned)),
            "swarm_action" => {
                self.swarm.notice = None;
                if let Some(v) = data.get("view") {
                    let parsed = serde_json::from_value(v.clone()).ok().flatten();
                    self.swarm.update(parsed);
                }
                Ok(())
            }
            _ => return,
        };
        if let Err(error) = res {
            self.command_failed(id, command, format!("Pi 回应格式错误：{error}"));
        }
    }

    fn command_failed(&mut self, id: Option<&str>, command: &str, error: String) {
        if matches!(command, "switch_session" | "new_session")
            || (command == "get_state" && !self.connected)
            || (command == "get_native_history"
                && (self.preview.view.is_some() || self.cached_open || (!self.busy() && !self.messages.is_empty())))
        {
            self.closed(error);
            return;
        }
        if command == "swarm_action" {
            if id != Some("swarm_get_view") {
                self.swarm.notice = Some(error);
            }
            return;
        }
        self.error = Some(error);
        match command {
            "get_native_history" => self.loading_history = false,
            "set_model" => self.model_choice.clone_from(&self.model),
            "prompt" => (self.restore_prompt(), self.generating = false).1,
            "steer" => {
                if let Some(req_id) = id
                    && let Some(idx) = self.ui.pending_steers.iter().position(|p| p.id == req_id)
                {
                    let failed = self.ui.pending_steers.remove(idx);
                    if self.draft.is_empty() && self.session_refs.is_empty() {
                        crate::composer_session_refs::restore_into(
                            &mut self.draft,
                            &mut self.session_refs,
                            &failed.message.text,
                        );
                    }
                }
            }
            "follow_up" => {
                if let Some(req_id) = id
                    && let Some(idx) = self
                        .ui
                        .pending_follow_ups
                        .iter()
                        .position(|(k, _)| k == req_id)
                {
                    let (_, text) = self.ui.pending_follow_ups.remove(idx);
                    if self.draft.is_empty() && self.session_refs.is_empty() {
                        crate::composer_session_refs::restore_into(
                            &mut self.draft,
                            &mut self.session_refs,
                            &text,
                        );
                    }
                }
            }
            "rewind_before" => self.ui.pending_edit_prompt = None,
            "get_branch_fork_messages" | "fork" | "clone" => {
                self.ui.pending_fork_user = None;
                self.loading_history = false;
            }
            _ => {}
        }
    }
}
