//! Older images are not sent over RPC until the timeline needs to draw them.
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::Arc,
};

use crate::{chat::Chat, chat_ui::types::MessageImage};
use serde_json::{Value, json};

pub const INLINE_BYTES: usize = 8 * 1024 * 1024;
const RETAIN_BYTES: usize = 12 * 1024 * 1024;
const IN_FLIGHT: usize = 2;

#[derive(Default)]
pub struct HistoryImages {
    loaded: HashMap<Arc<String>, Arc<String>>,
    pending: HashSet<Arc<String>>,
    visible: HashSet<Arc<String>>,
    requested: Vec<Arc<String>>,
    bytes: usize,
}

// The timeline is drawn synchronously on the UI thread. Bind the active chat's
// cache only for that pass, including the independent side-chat timeline.
thread_local! {
    static FRAME: RefCell<HistoryImages> = RefCell::default();
}

pub fn begin(chat: &mut Chat) {
    FRAME.set(std::mem::take(&mut chat.history_images));
}

pub fn resolve(image: &MessageImage) -> Arc<String> {
    let Some(key) = &image.history_ref else {
        return image.data.clone();
    };
    FRAME.with_borrow_mut(|frame| {
        let first = frame.visible.insert(key.clone());
        if let Some(data) = frame.loaded.get(key) {
            return data.clone();
        }
        if first
            && !frame.pending.contains(key)
            && frame.pending.len() + frame.requested.len() < IN_FLIGHT
        {
            frame.requested.push(key.clone());
        }
        image.data.clone()
    })
}

pub fn end(chat: &mut Chat) {
    let mut frame = FRAME.take();
    if frame.bytes > RETAIN_BYTES {
        frame.loaded.retain(|key, _| frame.visible.contains(key));
        frame.bytes = frame.loaded.values().map(|value| value.capacity()).sum();
    }
    frame.visible.clear();
    if !frame.requested.is_empty() && chat.sleeping {
        let _ = chat.wake_worker();
    }
    for key in frame.requested.drain(..) {
        if chat.connected
            && !chat.loading_history
            && chat.send(json!({
                "type": "get_native_image", "id": key, "historyRef": key
            }))
        {
            frame.pending.insert(key);
        }
    }
    chat.history_images = frame;
}

impl HistoryImages {
    pub fn trim_idle(&mut self) {
        self.loaded.clear();
        self.loaded.shrink_to_fit();
        self.bytes = 0;
    }

    pub fn receive(&mut self, id: Option<&str>, result: Result<Value, String>) {
        let Some(id) = id else { return };
        let Some(key) = self.pending.take(&id.to_owned()) else {
            return;
        };
        let mut encoded = String::new();
        if let Ok(mut reply) = result
            && reply["historyRef"].as_str() == Some(id)
            && let Value::String(data) = reply["data"].take()
        {
            encoded = data;
        }
        // A stale reference must not cause an RPC loop. Full refresh resets it.
        self.bytes += encoded.capacity();
        self.loaded.insert(key, Arc::new(encoded));
    }
}
