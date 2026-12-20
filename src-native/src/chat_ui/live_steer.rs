use cpui::{IconName, Ui};
use serde_json::Value;

use crate::{
    chat::Chat,
    chat_ui::{
        exchange_tools::effective_segments,
        state::now_ms,
        types::{Message, MessageImage},
    },
    protocol::{Event, command},
    skin,
};

#[derive(Clone, Debug)]
pub struct PendingSteer {
    pub id: String,
    pub message: Message,
}

pub fn parse_user_end(msg: &Value) -> Option<Event> {
    let mut text_parts = Vec::new();
    let mut images = Vec::new();
    if let Some(s) = msg["content"].as_str() {
        text_parts.push(s.to_owned());
    } else if let Some(arr) = msg["content"].as_array() {
        for block in arr {
            match block["type"].as_str().unwrap_or("") {
                "text" => {
                    if let Some(t) = block["text"].as_str() {
                        text_parts.push(t.to_owned());
                    }
                }
                "image" => {
                    if let Some(data) = block["data"].as_str().filter(|s| !s.is_empty()) {
                        let mime_type = block["mimeType"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("image/png")
                            .to_owned();
                        images.push(MessageImage {
                            history_ref: None,
                            mime_type,
                            data: data.to_owned().into(),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    Some(Event::UserEnd(Message {
        role: "user".into(),
        text: text_parts.join("\n"),
        images,
        timestamp: msg["timestamp"].as_u64(),
        ..Message::default()
    }))
}

pub fn string_array(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

pub fn apply_user_end(chat: &mut Chat, mut msg: Message) {
    if !chat.is_ephemeral() {
        chat.session_persisted = true;
        chat.refreshing_projects = true;
        if chat.session_file.is_none() {
            chat.send_command(command("get_state"));
        }
    }
    if chat.prompt.is_some() && !chat.ui.prompt_confirmed {
        chat.ui.prompt_confirmed = true;
        return;
    }
    if msg.timestamp.is_none() {
        msg.timestamp = Some(now_ms());
    }
    if let Some(claimed) = claim_pending_steer(&mut chat.ui.pending_steers, &msg.text) {
        if msg.images.is_empty() && !claimed.message.images.is_empty() {
            msg.images = claimed.message.images;
        }
        msg.steered = true;
    } else if last_live_is_tool_round(&chat.ui.live_rounds) {
        msg.steered = true;
    }
    chat.ui.live_rounds.push(msg);
}

fn claim_pending_steer(pending: &mut Vec<PendingSteer>, incoming_text: &str) -> Option<PendingSteer> {
    let trimmed = incoming_text.trim();
    if let Some(idx) = pending
        .iter()
        .position(|p| p.message.text.trim() == trimmed)
    {
        return Some(pending.remove(idx));
    }
    if let Some(idx) = pending.iter().position(|p| {
        let orig = p.message.text.trim();
        !orig.is_empty() && trimmed.starts_with(orig)
    }) {
        return Some(pending.remove(idx));
    }
    if !pending.is_empty() {
        return Some(pending.remove(0));
    }
    None
}

fn last_live_is_tool_round(rounds: &[Message]) -> bool {
    rounds.iter().rev().find(|m| m.role == "assistant").is_some_and(|m| {
        effective_segments(m)
            .iter()
            .any(|seg| seg.kind == "toolCall")
    })
}

pub fn render_follow_up_queue(ui: &mut Ui<'_>, items: &[String]) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.reveal("composer-follow-up-queue", !items.is_empty(), |ui| {
        if items.is_empty() {
            return;
        }
        ui.column()
            .w_fill()
            .gap(layout.tiny)
            .px(layout.tiny)
            .pb(layout.small)
            .children(|ui| {
                for text in items {
                    ui.row()
                        .w_fill()
                        .px(layout.small)
                        .py(6.0)
                        .gap(layout.small)
                        .rounded(layout.item_radius)
                        .bg(colors.surface)
                        .border(1, colors.hairline)
                        .items_center()
                        .children(|ui| {
                            ui.icon(IconName::ArrowRight)
                                .size(13)
                                .text_color(colors.tertiary)
                                .passive();
                            ui.text(text)
                                .text_size(13.0)
                                .text_color(colors.secondary)
                                .truncate()
                                .w_fill();
                            ui.text("排队")
                                .text_size(11.0)
                                .text_color(colors.tertiary)
                                .no_shrink();
                        });
                }
            });
    });
}
