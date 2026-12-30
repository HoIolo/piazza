use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::{
    chat::Chat,
    chat_ui::send_flight::FlightKind,
    swarm::model::SwarmPhase,
    worker::Worker,
};

/// Idle threshold before sleeping the Node worker while the window is active/focused.
const IDLE_SLEEP_FOCUSED: Duration = Duration::from_secs(600);
/// Idle threshold before sleeping the Node worker while minimized or unfocused.
const IDLE_SLEEP_BACKGROUND: Duration = Duration::from_secs(300);
/// Minimum custom override via `PIAZZA_WORKER_IDLE_MS` (unless set to `0` to disable).
const MIN_OVERRIDE_MS: u64 = 1_000;

/// User prompt already committed optimistically to the UI while the sleeping Node worker
/// finishes booting in the background, so sending after idle has 0ms perceived UI freeze.
pub(crate) struct WakePrompt {
    pub(crate) message: String,
    pub(crate) images_content: Vec<Value>,
}

fn sleep_timeout(minimized: bool, focused: bool) -> Option<Duration> {
    if let Ok(raw) = std::env::var("PIAZZA_WORKER_IDLE_MS") {
        let trimmed = raw.trim();
        if let Ok(ms) = trimmed.parse::<u64>() {
            if ms == 0 {
                return None;
            }
            return Some(Duration::from_millis(ms.max(MIN_OVERRIDE_MS)));
        }
    }
    Some(if minimized || !focused {
        IDLE_SLEEP_BACKGROUND
    } else {
        IDLE_SLEEP_FOCUSED
    })
}

impl Chat {
    pub(crate) fn touch_activity(&mut self) {
        self.last_activity = Some(Instant::now());
    }

    /// True only when retiring the Node worker cannot interrupt any in-flight turn,
    /// tool, compaction, switch, dialog, or live swarm state.
    pub(crate) fn can_sleep(&self) -> bool {
        !self.ephemeral
            && self.worker.is_some()
            && self.connected
            && !self.sleeping
            && !self.loading_history
            && self.switching.is_none()
            && !self.cached_open
            && !self.has_pending_work()
            && self.preview.view.is_none()
            && self.waker.is_some()
            && !self.swarm.view.as_ref().is_some_and(|v| {
                matches!(v.phase, SwarmPhase::Running | SwarmPhase::Paused)
            })
    }

    /// Retires the idle Node worker while keeping cached messages, model list,
    /// commands, composer state, and history revision intact for seamless auto-wake.
    pub(crate) fn enter_sleep(&mut self) -> bool {
        if !self.can_sleep() {
            return false;
        }
        self.retire_worker();
        self.connected = false;
        self.sleeping = true;
        self.waking_from_sleep = false;
        self.loading_history = false;
        self.switching = None;
        self.cached_open = false;
        self.wake_prompt = None;
        self.wake_commands.clear();
        self.wake_resume = false;
        if !self.session_persisted && self.messages.is_empty() {
            self.session = None;
            self.session_file = None;
        }
        true
    }

    /// Evaluates idle auto-sleep against `now`. Returns `(entered_sleep, next_check_delay)`.
    pub(crate) fn check_idle_sleep(
        &mut self,
        now: Instant,
        minimized: bool,
        focused: bool,
    ) -> (bool, Option<Duration>) {
        if !self.can_sleep() {
            if self.has_pending_work() {
                self.last_activity = Some(now);
            }
            return (false, None);
        }
        let Some(timeout) = sleep_timeout(minimized, focused) else {
            return (false, None);
        };
        let last = *self.last_activity.get_or_insert(now);
        let elapsed = now.saturating_duration_since(last);
        if elapsed >= timeout {
            return (self.enter_sleep(), None);
        }
        (false, Some(timeout - elapsed))
    }

    pub(crate) fn wake_worker(&mut self) -> bool {
        if self.has_worker() {
            self.sleeping = false;
            return true;
        }
        if !self.sleeping {
            return false;
        }
        let Some(waker) = self.waker.clone() else {
            return false;
        };
        let resume_path = self
            .session_persisted
            .then(|| self.session_path().map(str::to_owned))
            .flatten();
        self.session = resume_path.clone();
        let initial_model = if resume_path.is_none() {
            self.model
                .as_ref()
                .map(|m| (m.provider.clone(), m.id.clone()))
        } else {
            None
        };
        let desired_thinking = if resume_path.is_none() && !self.thinking_level.is_empty() {
            Some(self.thinking_level.clone())
        } else {
            None
        };
        self.sleeping = false;
        self.waking_from_sleep = true;
        self.cached_open = true;
        self.error = None;
        self.touch_activity();
        match Worker::start_with_model(
            self.cwd.clone(),
            resume_path,
            self.ephemeral,
            initial_model,
            waker,
        ) {
            Ok(worker) => {
                self.attach_worker(worker);
                if let Some(level) = desired_thinking {
                    self.wake_commands.push_back(json!({
                        "type": "set_thinking_level",
                        "id": "set_thinking_level",
                        "level": level,
                    }));
                }
                true
            }
            Err(error) => {
                self.closed(error);
                false
            }
        }
    }

    /// Silently begins waking a sleeping worker as soon as the user starts typing, clicking,
    /// or attaching in the composer, so Node is usually already warm before Enter is pressed.
    pub(crate) fn prewarm_if_sleeping(&mut self) {
        if self.sleeping {
            let _ = self.wake_worker();
        }
    }

    pub(crate) fn wake_and_submit(&mut self) {
        if self.model.is_none()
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
        // Optimistically commit the turn to the UI immediately (clear composer, play send-flight,
        // render user bubble + live status line), then dispatch the RPC prompt once the worker
        // finishes handshaking — eliminating any visible freeze when sending after idle sleep.
        let raw_draft = std::mem::take(&mut self.draft);
        let refs = std::mem::take(&mut self.session_refs);
        let prompt = crate::composer_session_refs::compose_prompt(&raw_draft, &refs);
        let sent_images = self.images.message_images();
        let images_content = self.images.content();
        let flight_text = prompt.clone();
        let flight_images = sent_images.clone();
        (self.error, self.prompt, self.prompt_images, self.tool) =
            (None, Some(prompt.clone()), sent_images, None);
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
        self.images.clear();
        self.stream.clear();
        self.thinking_stream.clear();
        self.wake_prompt = Some(WakePrompt {
            message: prompt,
            images_content,
        });
        if self.sleeping {
            let _ = self.wake_worker();
        }
    }

    pub(crate) fn wake_and_queue(&mut self, command: Value) -> bool {
        if self.waking_from_sleep {
            self.wake_commands.push_back(command);
            return true;
        }
        if !self.sleeping {
            return false;
        }
        self.wake_commands.push_back(command);
        if self.wake_worker() {
            true
        } else {
            self.wake_commands.clear();
            false
        }
    }

    pub(crate) fn has_queued_model_change(&self) -> bool {
        self.wake_commands
            .iter()
            .any(|cmd| cmd["type"].as_str() == Some("set_model"))
    }

    pub(crate) fn flush_wake_commands(&mut self) {
        if !self.connected || self.loading_history || self.switching.is_some() {
            return;
        }
        while let Some(cmd) = self.wake_commands.pop_front() {
            if !self.send(cmd) {
                self.wake_commands.clear();
                self.wake_prompt = None;
                self.wake_resume = false;
                return;
            }
        }
        if let Some(queued) = self.wake_prompt.take() {
            let req = json!({
                "type": "prompt",
                "id": "prompt",
                "message": queued.message,
                "images": queued.images_content,
            });
            if !self.send(req) {
                self.closed("发送消息失败，请重试。".into());
                return;
            }
        }
        if std::mem::take(&mut self.wake_resume) {
            self.resume();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use cpui::Waker;
    use serde_json::{Value, json};

    use crate::{
        chat::Chat,
        protocol::{Event, Model},
        swarm::model::{SwarmPhase, SwarmView},
        worker::Worker,
    };

    fn test_model(id: &str) -> Model {
        serde_json::from_value(json!({"provider": "p", "id": id})).unwrap()
    }

    fn connected_chat(persisted: bool) -> Chat {
        let (worker, _inbox) = Worker::recording();
        let model = test_model("m1");
        Chat {
            worker: Some(worker),
            connected: true,
            waker: Some(Waker::new(|| {})),
            cwd: ".".into(),
            session: persisted.then(|| "A.jsonl".into()),
            session_file: Some("A.jsonl".into()),
            session_persisted: persisted,
            history_token: persisted.then(|| "rev1".into()),
            model: Some(model.clone()),
            model_choice: Some(model.clone()),
            models: vec![(Some(model.clone()), model)],
            thinking_level: "high".into(),
            last_activity: Some(Instant::now() - Duration::from_secs(700)),
            ..Chat::default()
        }
    }

    #[test]
    fn idle_sleep_skips_when_busy_compacting_or_swarm_active() {
        let now = Instant::now();

        let mut busy = connected_chat(true);
        busy.generating = true;
        assert!(!busy.can_sleep());
        assert_eq!(busy.check_idle_sleep(now, true, false), (false, None));
        assert!(busy.has_worker());

        let mut compacting = connected_chat(true);
        compacting.ui.compacting = true;
        assert!(!compacting.can_sleep());

        let mut ephemeral = connected_chat(false);
        ephemeral.ephemeral = true;
        assert!(!ephemeral.can_sleep());

        let mut swarm_running = connected_chat(true);
        swarm_running.swarm.view = Some(SwarmView {
            phase: SwarmPhase::Running,
            ..Default::default()
        });
        assert!(!swarm_running.can_sleep());

        let mut swarm_paused = connected_chat(true);
        swarm_paused.swarm.view = Some(SwarmView {
            phase: SwarmPhase::Paused,
            ..Default::default()
        });
        assert!(!swarm_paused.can_sleep());

        let mut swarm_ended = connected_chat(true);
        swarm_ended.swarm.view = Some(SwarmView {
            phase: SwarmPhase::Ended,
            ..Default::default()
        });
        assert!(swarm_ended.can_sleep());
    }

    #[test]
    fn enter_sleep_retires_worker_and_preserves_ui_state_and_composer_ready() {
        let mut chat = connected_chat(true);
        chat.draft = "继续写".into();
        let (slept, next) = chat.check_idle_sleep(Instant::now(), false, true);
        assert!(slept);
        assert_eq!(next, None);
        assert!(chat.sleeping);
        assert!(!chat.connected);
        assert!(!chat.has_worker());
        assert!(chat.error.is_none());
        assert!(chat.composer_ready());
        assert_eq!(chat.model.as_ref().map(|m| m.id.as_str()), Some("m1"));
        assert_eq!(chat.session_file.as_deref(), Some("A.jsonl"));
        assert_eq!(chat.history_token.as_deref(), Some("rev1"));
        assert_eq!(chat.draft, "继续写");
    }

    #[test]
    fn sleep_clears_unsaved_session_path_but_keeps_model_and_ready_state() {
        let mut chat = connected_chat(false);
        assert!(chat.enter_sleep());
        assert!(chat.sleeping);
        assert!(chat.session.is_none());
        assert!(chat.session_file.is_none());
        assert!(chat.composer_ready());
        assert_eq!(chat.model.as_ref().map(|m| m.id.as_str()), Some("m1"));
    }

    #[test]
    fn wake_flush_dispatches_queued_commands_and_optimistic_prompt() {
        let mut chat = connected_chat(false);
        assert!(chat.enter_sleep());
        chat.draft = "唤醒发送".into();
        // Simulate mid-wake prewarm + immediate Enter before handshake completes.
        chat.sleeping = false;
        chat.waking_from_sleep = true;
        chat.cached_open = true;
        let (worker, mut inbox) = Worker::recording();
        chat.worker = Some(worker);
        chat.loading_history = true;
        chat.wake_commands.push_back(json!({
            "type": "set_thinking_level",
            "id": "set_thinking_level",
            "level": "high",
        }));

        chat.submit();
        // Composer clears and live turn begins immediately (0ms perceived wait).
        assert!(chat.draft.is_empty());
        assert_eq!(chat.prompt.as_deref(), Some("唤醒发送"));
        assert!(chat.busy());
        assert!(chat.wake_prompt.is_some());

        chat.handle(Event::Response {
            command: "get_state".into(),
            id: None,
            result: Ok(json!({
                "sessionFile": "B.jsonl",
                "model": { "provider": "p", "id": "m1" },
                "thinkingLevel": "medium",
            })),
        });
        chat.handle(Event::Response {
            command: "get_native_history".into(),
            id: None,
            result: Ok(json!({ "revision": "r0", "messages": [] })),
        });

        let sent: Vec<Value> = std::iter::from_fn(|| inbox.try_recv().ok()).collect();
        assert!(
            sent.iter()
                .any(|v| v["type"] == "set_thinking_level" && v["level"] == "high"),
            "expected queued thinking level sync, got {sent:?}"
        );
        assert!(
            sent.iter()
                .any(|v| v["type"] == "prompt" && v["message"] == "唤醒发送"),
            "expected optimistic prompt to dispatch after wake, got {sent:?}"
        );
        assert!(chat.draft.is_empty());
        assert!(!chat.waking_from_sleep);
        assert!(chat.wake_prompt.is_none());
        assert!(chat.wake_commands.is_empty());
    }

    #[test]
    fn cancel_while_waking_restores_prompt_and_skips_rpc_dispatch() {
        let mut chat = connected_chat(true);
        assert!(chat.enter_sleep());
        chat.draft = "中途取消".into();
        chat.sleeping = false;
        chat.waking_from_sleep = true;
        chat.cached_open = true;
        let (worker, mut inbox) = Worker::recording();
        chat.worker = Some(worker);
        chat.loading_history = true;

        chat.submit();
        assert!(chat.draft.is_empty());
        assert!(chat.busy());

        chat.cancel();
        assert!(!chat.busy());
        assert!(chat.wake_prompt.is_none());
        assert_eq!(chat.draft, "中途取消");

        chat.handle(Event::Response {
            command: "get_state".into(),
            id: None,
            result: Ok(json!({
                "sessionFile": "A.jsonl",
                "model": { "provider": "p", "id": "m1" },
                "thinkingLevel": "high",
            })),
        });
        chat.handle(Event::Response {
            command: "get_native_history".into(),
            id: None,
            result: Ok(json!({ "unchanged": true, "revision": "rev1" })),
        });

        let sent: Vec<Value> = std::iter::from_fn(|| inbox.try_recv().ok()).collect();
        assert!(
            !sent.iter().any(|v| v["type"] == "prompt"),
            "cancelled wake prompt must not be sent, got {sent:?}"
        );
    }
}
