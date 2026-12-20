use serde_json::{Value, json};

use crate::{chat::Chat, context_window, protocol};

impl Chat {
    pub fn submit(&mut self) {
        if self.cached_open {
            return self.stage_send();
        }
        if !self.connected
            || self.model.is_none()
            || self.busy()
            || self.images.loading()
            || (self.draft.trim().is_empty() && !self.images.has_images())
        {
            return;
        }
        let prompt = std::mem::take(&mut self.draft);
        let sent_images = self.images.message_images();
        let req = json!({ "type": "prompt", "id": "prompt", "message": prompt, "images": self.images.content() });
        if self.send(req) {
            (self.error, self.prompt, self.prompt_images, self.tool) =
                (None, Some(prompt), sent_images, None);
            self.ui.start_turn();
            (
                self.images.clear(),
                self.stream.clear(),
                self.thinking_stream.clear(),
            );
        } else {
            self.draft = prompt;
        }
    }

    pub fn cancel(&mut self) {
        if self.pending_send.take().is_some() {
            return;
        }
        self.send(protocol::command("abort"));
    }

    pub fn steer(&mut self, mode: &str) {
        if !self.connected
            || !self.busy()
            || self.images.loading()
            || (self.draft.trim().is_empty() && !self.images.has_images())
        {
            return;
        }
        let rpc_mode = if mode == "followUp" {
            "follow_up"
        } else {
            mode
        };
        let message = std::mem::take(&mut self.draft);
        let sent_images = self.images.message_images();
        let req_id = format!("{rpc_mode}:{}", self.ui.next_steer_seq());
        let req = json!({
            "type": rpc_mode,
            "id": req_id,
            "message": message,
            "images": self.images.content(),
        });
        if self.send(req) {
            self.error = None;
            self.images.clear();
            if rpc_mode == "steer" {
                self.ui
                    .pending_steers
                    .push(crate::chat_ui::live_steer::PendingSteer {
                        id: req_id,
                        message: crate::chat_ui::types::Message {
                            role: "user".into(),
                            text: message,
                            images: sent_images,
                            steered: true,
                            timestamp: Some(crate::chat_ui::state::now_ms()),
                            ..Default::default()
                        },
                    });
            } else if rpc_mode == "follow_up" {
                self.ui.pending_follow_ups.push((req_id, message));
            }
        } else {
            self.draft = message;
        }
    }

    pub fn set_context_window(&mut self, window: u64) {
        let Some((provider, id)) = self
            .model
            .as_ref()
            .map(|m| (m.provider.clone(), m.id.clone()))
        else {
            return;
        };
        self.context_windows
            .insert(context_window::model_key(&provider, &id), window);
        if let Some(model) = &mut self.model {
            model.context_window = window;
        }
        if let Err(error) = context_window::persist(&provider, &id, window, true, true) {
            self.error = Some(error);
            return;
        }
        self.error = None;
        if self.worker.is_some() {
            self.send(context_window::sync_command());
        }
    }

    pub(super) fn sync_compaction_for_model(&mut self, provider: &str, id: &str) {
        let Some(&saved) = self
            .context_windows
            .get(&context_window::model_key(provider, id))
        else {
            return;
        };
        if context_window::persist(provider, id, saved, false, false).is_ok()
            && let Some(worker) = &self.worker
        {
            let _ = worker.send(context_window::sync_command());
        }
    }

    pub fn load_history(&mut self) {
        if self.loading_history {
            return;
        }
        let mut req = protocol::history();
        if let Some(token) = &self.history_token {
            req["ifRevision"] = json!(token);
        }
        if self.send(req) {
            self.loading_history = true;
        } else if !self.busy() && !self.messages.is_empty() {
            self.closed("会话历史校验失败，请重新连接。".into());
        }
    }

    pub fn change_model(&mut self) {
        if let Some(model) = self.model_choice.as_ref() {
            let req = json!({
                "type": "set_model",
                "id": "set_model",
                "provider": model.provider,
                "modelId": model.id,
            });
            if !self.send(req) {
                self.model_choice.clone_from(&self.model);
            }
        }
    }

    pub fn set_thinking_level(&mut self, level: &str) {
        self.thinking_level = level.to_owned();
        self.send(
            json!({ "type": "set_thinking_level", "id": "set_thinking_level", "level": level }),
        );
    }

    pub fn refresh_models(&mut self) {
        self.send(protocol::command("refresh_models"));
    }

    pub fn answer(&mut self, answer: protocol::Answer) {
        let Some(request) = self.requests.front() else {
            return;
        };
        if self.send(request.answer(answer)) {
            self.requests.pop_front();
            self.reset_request_text();
        }
    }

    pub(super) fn reset_request_text(&mut self) {
        self.request_text = self
            .requests
            .front()
            .map(|r| r.prefill.clone())
            .unwrap_or_default();
    }

    pub(super) fn restore_prompt(&mut self) {
        if let Some(prompt) = self.prompt.take() {
            self.draft = prompt;
        }
    }

    pub fn send_command(&mut self, command: Value) -> bool {
        self.send(command)
    }

    pub(super) fn send(&mut self, command: Value) -> bool {
        let res = self
            .worker
            .as_ref()
            .ok_or_else(|| "Pi 未连接".into())
            .and_then(|w| w.send(command));
        if let Err(error) = res {
            self.error = Some(error);
            return false;
        }
        true
    }
}
