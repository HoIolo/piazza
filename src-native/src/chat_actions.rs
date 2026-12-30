use serde_json::{Value, json};

use crate::{
    chat::Chat,
    chat_ui::send_flight::FlightKind,
    context_window, protocol,
};

impl Chat {
    pub fn submit(&mut self) {
        if self.sleeping || self.waking_from_sleep {
            return self.wake_and_submit();
        }
        if self.cached_open {
            return self.stage_send();
        }
        if !self.connected
            || self.model.is_none()
            || self.busy()
            || self.images.loading()
            || (self.draft.trim().is_empty()
                && !self.images.has_images()
                && self.session_refs.is_empty())
        {
            self.ui.send_flight.disarm();
            return;
        }
        if !self.images.has_images()
            && self.session_refs.is_empty()
            && let Some((to, text)) = self.swarm.parse_direct_mention_prefix(&self.draft)
            && !text.is_empty()
        {
            self.ui.send_flight.disarm();
            self.draft.clear();
            self.apply_swarm_action(crate::swarm::SwarmUiAction::DirectMessage { to, text });
            return;
        }
        let raw_draft = std::mem::take(&mut self.draft);
        let refs = std::mem::take(&mut self.session_refs);
        let prompt = crate::composer_session_refs::compose_prompt(&raw_draft, &refs);
        let sent_images = self.images.message_images();
        let req = json!({ "type": "prompt", "id": "prompt", "message": prompt, "images": self.images.content() });
        if self.send(req) {
            let flight_text = prompt.clone();
            let flight_images = sent_images.clone();
            (self.error, self.prompt, self.prompt_images, self.tool) =
                (None, Some(prompt), sent_images, None);
            self.ui.start_turn();
            if !self.ephemeral
                && let Some(turn_key) = self.ui.turn_started_ms
            {
                self.turn_diff
                    .begin_turn(&self.cwd, turn_key, self.waker.clone());
            }
            self.ui
                .send_flight
                .launch_if_armed(FlightKind::Prompt, flight_text, flight_images);
            self.ui.history.begin_send_scroll();
            (
                self.images.clear(),
                self.stream.clear(),
                self.thinking_stream.clear(),
            );
        } else {
            self.ui.send_flight.disarm();
            self.draft = raw_draft;
            self.session_refs = refs;
        }
    }

    pub fn cancel(&mut self) {
        if self.pending_send.take().is_some() {
            self.ui.send_flight.disarm();
            return;
        }
        if let Some(queued) = self.wake_prompt.take() {
            self.prompt = None;
            self.prompt_images.clear();
            self.turn_diff.clear();
            self.ui.finish_turn(false);
            self.ui.send_flight.clear();
            if self.draft.is_empty() && self.session_refs.is_empty() {
                crate::composer_session_refs::restore_into(
                    &mut self.draft,
                    &mut self.session_refs,
                    &queued.message,
                );
            }
            return;
        }
        self.send(protocol::command("abort"));
    }

    pub fn steer(&mut self, mode: &str) {
        if !self.connected
            || !self.busy()
            || self.images.loading()
            || (self.draft.trim().is_empty()
                && !self.images.has_images()
                && self.session_refs.is_empty())
        {
            self.ui.send_flight.disarm();
            return;
        }
        if !self.images.has_images()
            && self.session_refs.is_empty()
            && let Some((to, text)) = self.swarm.parse_direct_mention_prefix(&self.draft)
            && !text.is_empty()
        {
            self.ui.send_flight.disarm();
            self.draft.clear();
            self.apply_swarm_action(crate::swarm::SwarmUiAction::DirectMessage { to, text });
            return;
        }
        let rpc_mode = if mode == "followUp" {
            "follow_up"
        } else {
            mode
        };
        let raw_draft = std::mem::take(&mut self.draft);
        let refs = std::mem::take(&mut self.session_refs);
        let message = crate::composer_session_refs::compose_prompt(&raw_draft, &refs);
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
                let flight_text = message.clone();
                let flight_images = sent_images.clone();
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
                self.ui
                    .send_flight
                    .launch_if_armed(FlightKind::Steer, flight_text, flight_images);
                self.ui.history.begin_send_scroll();
            } else if rpc_mode == "follow_up" {
                self.ui.send_flight.disarm();
                self.ui.pending_follow_ups.push((req_id, message));
            } else {
                self.ui.send_flight.disarm();
            }
        } else {
            self.ui.send_flight.disarm();
            self.draft = raw_draft;
            self.session_refs = refs;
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
        if let Err(error) = context_window::persist(&provider, &id, window) {
            self.error = Some(error);
            return;
        }
        self.context_policy = None;
        self.context_windows
            .insert(context_window::model_key(&provider, &id), window);
        if let Some(model) = &mut self.model {
            model.context_window = window;
        }
        self.error = None;
        if self.worker.is_some() {
            self.send(context_window::sync_command());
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
        let Some(model) = self.model_choice.clone() else {
            return;
        };
        let req = json!({
            "type": "set_model",
            "id": "set_model",
            "provider": model.provider,
            "modelId": model.id,
        });
        if self.sleeping || self.waking_from_sleep {
            self.model = Some(model);
            if self.waking_from_sleep || self.session_persisted || !self.messages.is_empty() {
                if !self.wake_and_queue(req) {
                    self.model_choice.clone_from(&self.model);
                }
            } else {
                let _ = self.wake_worker();
            }
            return;
        }
        if !self.send(req) {
            self.model_choice.clone_from(&self.model);
        }
    }

    pub fn set_thinking_level(&mut self, level: &str) {
        self.thinking_level = level.to_owned();
        let req =
            json!({ "type": "set_thinking_level", "id": "set_thinking_level", "level": level });
        if self.sleeping || self.waking_from_sleep {
            if self.waking_from_sleep || self.session_persisted || !self.messages.is_empty() {
                let _ = self.wake_and_queue(req);
            } else {
                let _ = self.wake_worker();
            }
            return;
        }
        self.send(req);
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
        self.ui.send_flight.clear();
        if let Some(prompt) = self.prompt.take() {
            crate::composer_session_refs::restore_into(
                &mut self.draft,
                &mut self.session_refs,
                &prompt,
            );
        }
    }

    pub fn send_command(&mut self, command: Value) -> bool {
        self.send(command)
    }

    pub fn request_swarm_view(&mut self) {
        if self.worker.is_some() {
            let _ = self.worker.as_ref().unwrap().send(json!({
                "type": "swarm_action",
                "id": "swarm_get_view",
                "action": { "kind": "get_view" },
            }));
        }
    }

    pub fn apply_swarm_action(
        &mut self,
        action: crate::swarm::SwarmUiAction,
    ) -> Option<crate::swarm::SwarmUiAction> {
        use crate::swarm::SwarmUiAction;
        let payload = match action {
            SwarmUiAction::Pause => json!({ "kind": "pause" }),
            SwarmUiAction::Resume => json!({ "kind": "resume" }),
            SwarmUiAction::End => json!({ "kind": "end" }),
            SwarmUiAction::DirectMessage { to, text } => {
                json!({ "kind": "direct_message", "to": to, "text": text })
            }
            SwarmUiAction::Land(worker) => json!({ "kind": "land", "worker": worker }),
            SwarmUiAction::UndoLanding(landing_id) => {
                json!({ "kind": "undo_landing", "landingId": landing_id })
            }
            SwarmUiAction::Discard(worker) => json!({ "kind": "discard", "worker": worker }),
            ui_action => return Some(ui_action),
        };
        self.swarm.notice = None;
        self.send(json!({
            "type": "swarm_action",
            "id": "swarm_action",
            "action": payload,
        }));
        None
    }

    pub(super) fn send(&mut self, command: Value) -> bool {
        if self.sleeping {
            return self.wake_and_queue(command);
        }
        self.touch_activity();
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
