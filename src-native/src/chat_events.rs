use serde_json::Value;

use crate::{
    chat::Chat,
    chat_ui::rpc,
    context_window,
    protocol::{Event, History, Models, PiCommand},
};

const HIDDEN_COMMANDS: [&str; 2] = ["piazza-resume-session", context_window::SYNC_COMMAND];
const UI_REQUESTS: [&str; 4] = ["select", "confirm", "input", "editor"];

impl Chat {
    pub(super) fn handle(&mut self, event: Event) {
        let Some(event) = rpc::apply_stream_event(self, event) else {
            return;
        };
        match event {
            Event::Response {
                id,
                command,
                result,
            } => {
                self.handle_response(id.as_deref(), &command, result);
            }
            Event::MessageError(error) => self.error = Some(error),
            Event::Settled { aborted } => self.finish_turn(aborted),
            Event::Request(req) if UI_REQUESTS.contains(&req.method.as_str()) => {
                self.requests.push_back(req);
                if self.requests.len() == 1 {
                    self.reset_request_text();
                }
            }
            Event::Closed(error) => self.closed(error),
            _ => {}
        }
    }

    fn handle_response(&mut self, id: Option<&str>, command: &str, result: Result<Value, String>) {
        if id == Some(context_window::SYNC_REQUEST_ID) {
            if let Err(error) = result {
                self.error = Some(error);
            }
            return;
        }
        let data = match result {
            Ok(data) => data,
            Err(error) => return self.command_failed(command, error),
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
                        .filter(|x| !HIDDEN_COMMANDS.contains(&x.name.as_str()))
                        .collect();
                }),
            "get_session_stats" => Ok(self.update_stats(&data)),
            "get_native_history" => serde_json::from_value(data).map(|p| self.update_history(p)),
            "set_model" => serde_json::from_value(data).map(|m| self.update_model(m)),
            "switch_session" | "new_session" => Ok(self.on_session_switched(&data)),
            "seed_from_session" => Ok(self.load_history()),
            "prompt" => Ok(self.accept_prompt(&data)),
            "abort" => Ok(()),
            "rewind_before" => Ok(rpc::handle_rewind_response(self, &data)),
            "get_branch_fork_messages" => Ok(rpc::handle_fork_lookup(self, &data)),
            "fork" | "clone" => Ok(rpc::sync_forked(self, &data)),
            "export_html" => Ok(self.exported_html = data["path"].as_str().map(str::to_owned)),
            _ => return,
        };
        if let Err(error) = res {
            self.command_failed(command, format!("Pi 回应格式错误：{error}"));
        }
    }

    fn command_failed(&mut self, command: &str, error: String) {
        self.error = Some(error);
        match command {
            "get_native_history" | "switch_session" | "new_session" => self.loading_history = false,
            "set_model" => self.model_choice.clone_from(&self.model),
            "prompt" => (self.restore_prompt(), self.generating = false).1,
            "rewind_before" => self.ui.pending_edit_prompt = None,
            "get_branch_fork_messages" => self.ui.pending_fork_user = None,
            _ => {}
        }
    }

    fn update_history(&mut self, page: History) {
        self.loading_history = false;
        self.messages = page.messages;
        self.timeline_content = None;
        if !self.busy() {
            self.stream.clear();
            self.thinking_stream.clear();
            self.ui.paused |= crate::chat_ui::exchange_tools::was_paused(&self.messages);
        }
    }

    fn accept_prompt(&mut self, data: &Value) {
        self.generating = data["disposition"].as_str() != Some("handled");
        if !self.generating {
            self.finish_turn(false);
        }
    }

    fn finish_turn(&mut self, aborted: bool) {
        if !self.busy() && !self.ui.compacting {
            return;
        }
        (self.generating, self.prompt, self.tool) = (false, None, None);
        self.prompt_images.clear();
        self.refreshing_projects = true;
        self.thinking_stream.clear();
        self.requests.clear();
        let paused = aborted
            || crate::chat_ui::exchange_tools::was_paused(&self.ui.live_rounds)
            || crate::chat_ui::exchange_tools::was_paused(&self.messages);
        self.ui.finish_turn(paused);
        self.send(crate::protocol::command("get_state"));
        self.send(crate::protocol::command("get_session_stats"));
        self.load_history();
    }

    fn closed(&mut self, error: String) {
        (
            self.worker,
            self.connected,
            self.loading_history,
            self.generating,
        ) = (None, false, false, false);
        self.requests.clear();
        self.ui.finish_turn(false);
        self.restore_prompt();
        self.error = Some(error);
    }
}
