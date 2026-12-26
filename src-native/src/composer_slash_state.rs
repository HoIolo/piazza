use cpui::{Key, Ui};

use crate::{chat::Chat, composer::Outcome, protocol};

const LOCAL_ACTIONS: [(&str, &str); 3] = [
    ("new", "开始新对话"),
    ("compact", "压缩当前会话上下文"),
    ("swarm", "开启蜂巢多工蜂并行协作"),
];

pub enum SlashPick {
    Insert(String),
    NewSession,
    Compact,
}

pub struct SlashItem {
    pub name: String,
    pub description: String,
    pub source: String,
}

pub fn group_title(source: &str) -> &'static str {
    match source {
        "builtin" => "常用命令",
        "skill" => "技能",
        "prompt" => "提示词模板",
        _ => "扩展命令",
    }
}

fn source_rank(source: &str, name: &str) -> u8 {
    if source == "builtin" {
        0
    } else if source == "skill" || name.starts_with("skill:") {
        1
    } else if source == "prompt" {
        2
    } else {
        3
    }
}

fn normalized_source(source: &str, name: &str) -> String {
    if !source.is_empty() {
        source.to_owned()
    } else if name.starts_with("skill:") {
        "skill".into()
    } else {
        "extension".into()
    }
}

/// Exact React `useSlashMenu` trigger regex: `/^\/([\p{L}\p{N}_.:-]*)$/u`.
pub fn slash_query(draft: &str) -> Option<String> {
    let rest = draft.strip_prefix('/')?;
    rest.chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | '-'))
        .then(|| rest.to_lowercase())
}

pub fn slash_items(chat: &Chat, query: &str) -> Vec<SlashItem> {
    let mut all: Vec<SlashItem> = Vec::with_capacity(chat.commands.len() + LOCAL_ACTIONS.len());
    for (name, desc) in LOCAL_ACTIONS {
        all.push(SlashItem {
            name: name.into(),
            description: desc.into(),
            source: "builtin".into(),
        });
    }
    for c in &chat.commands {
        if c.name.ends_with("-rpc") || c.name.ends_with("_rpc") {
            continue;
        }
        if all.iter().any(|existing| existing.name == c.name) {
            continue;
        }
        all.push(SlashItem {
            name: c.name.clone(),
            description: c.description.clone(),
            source: normalized_source(&c.source, &c.name),
        });
    }
    let mut matched: Vec<SlashItem> = all
        .into_iter()
        .filter(|c| {
            query.is_empty()
                || c.name.to_lowercase().contains(query)
                || c.description.to_lowercase().contains(query)
        })
        .collect();
    matched.sort_by_key(|c| {
        let rank = source_rank(&c.source, &c.name);
        if query.is_empty() {
            (rank, 0u8)
        } else {
            let lower = c.name.to_lowercase();
            let prefix = u8::from(!lower.starts_with(query));
            (prefix, rank)
        }
    });
    matched.truncate(24);
    matched
}

pub fn sync_open(chat: &mut Chat, busy: bool) -> Option<String> {
    if chat.slash_last_draft != chat.draft {
        chat.slash_dismissed = None;
        chat.slash_index = 0;
        if chat.mention_dismissed.as_deref() != Some(chat.draft.as_str()) {
            chat.mention_dismissed = None;
        }
        chat.slash_last_draft = chat.draft.clone();
    }
    let ready = (chat.connected || chat.sleeping || chat.waking_from_sleep)
        && !busy
        && (!chat.loading_history || chat.waking_from_sleep)
        && !chat.attach_open;
    if !ready || chat.slash_dismissed.as_deref() == Some(chat.draft.as_str()) {
        return None;
    }
    slash_query(&chat.draft)
}

pub fn handle_keys(chat: &mut Chat, ui: &mut Ui<'_>, query: &str) -> Option<SlashPick> {
    if ui.take_key(Key::Escape) {
        chat.slash_dismissed = Some(chat.draft.clone());
        return None;
    }
    let items = slash_items(chat, query);
    if items.is_empty() || ui.input().shift || ui.input().command {
        return None;
    }
    let len = items.len();
    chat.slash_index = chat.slash_index.min(len - 1);
    if ui.take_key(Key::Enter) || ui.take_key(Key::Tab) {
        return Some(pick_for(&items[chat.slash_index].name));
    }
    if ui.take_key(Key::Up) {
        chat.slash_index = (chat.slash_index + len - 1) % len;
    } else if ui.take_key(Key::Down) {
        chat.slash_index = (chat.slash_index + 1) % len;
    }
    None
}

pub fn pick_for(name: &str) -> SlashPick {
    match name {
        "new" => SlashPick::NewSession,
        "compact" => SlashPick::Compact,
        _ => SlashPick::Insert(name.to_owned()),
    }
}

pub fn apply_pick(chat: &mut Chat, pick: SlashPick, outcome: &mut Outcome) {
    match pick {
        SlashPick::Insert(name) => {
            chat.draft = format!("/{name} ");
            chat.slash_dismissed = None;
            chat.slash_last_draft = chat.draft.clone();
            chat.focus_draft_end = true;
        }
        SlashPick::Compact => {
            chat.draft.clear();
            chat.slash_last_draft.clear();
            chat.send_command(protocol::command("compact"));
            chat.focus_draft_end = true;
        }
        SlashPick::NewSession => {
            chat.draft.clear();
            chat.slash_last_draft.clear();
            outcome.new_session = true;
        }
    }
}
