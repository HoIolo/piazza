use std::collections::HashMap;
use std::sync::Mutex;

use serde::Serialize;
use super::Host;

const EVENT: &str = "super-agent://live-reply";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(crate) enum ReplyTarget {
    Reply { turn_id: i64 },
    Delivery { run_id: i64, revision: i64 },
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LiveReply {
    chat_id: String,
    #[serde(flatten)]
    pub(crate) target: ReplyTarget,
    pub(crate) text: String,
}

#[derive(Default)]
pub(crate) struct LiveReplies(Mutex<HashMap<ReplyTarget, LiveReply>>);

pub(crate) fn super_agent_live_replies(
    host: &Host,
    chat_id: String,
) -> Result<Vec<LiveReply>, String> {
    let frames = host.replies().0.lock().map_err(|error| error.to_string())?;
    Ok(frames
        .values()
        .filter(|frame| frame.chat_id == chat_id)
        .cloned()
        .collect())
}

pub(super) struct ReplyStream<'a> {
    app: &'a Host,
    frame: LiveReply,
}

impl<'a> ReplyStream<'a> {
    pub(super) fn new(app: &'a Host, chat_id: &str, target: ReplyTarget) -> Self {
        Self {
            app,
            frame: LiveReply {
                chat_id: chat_id.to_owned(),
                target,
                text: String::new(),
            },
        }
    }

    pub(super) fn append(&mut self, delta: &str) {
        self.frame.text.push_str(delta);
        let replies = self.app.replies();
        if let Ok(mut frames) = replies.0.lock() {
            frames.insert(self.frame.target, self.frame.clone());
        }
        let _ = self.app.emit(EVENT, &self.frame);
    }

    pub(super) fn reset(&mut self) {
        if self.frame.text.is_empty() {
            return;
        }
        self.frame.text.clear();
        let replies = self.app.replies();
        if let Ok(mut frames) = replies.0.lock() {
            frames.insert(self.frame.target, self.frame.clone());
        }
        let _ = self.app.emit(EVENT, &self.frame);
    }
}

impl Drop for ReplyStream<'_> {
    fn drop(&mut self) {
        let replies = self.app.replies();
        let Ok(mut frames) = replies.0.lock() else { return };
        frames.remove(&self.frame.target);
    }
}
