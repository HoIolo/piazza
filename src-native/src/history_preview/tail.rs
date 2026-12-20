use crate::{chat::same_path, protocol::Message};
use serde_json::Value;
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::Path,
};

const TAIL: u64 = 2 * 1024 * 1024;
const MAX_MESSAGES: usize = 96;

pub(super) fn read(path: &str, cwd: &str) -> Option<Vec<Message>> {
    let root = crate::data_dir::sessions_dir().ok()?.canonicalize().ok()?;
    let path = Path::new(path).canonicalize().ok()?;
    if !path.starts_with(root) || path.extension()? != "jsonl" {
        return None;
    }
    read_file(&path, cwd)
}

pub(super) fn read_file(path: &Path, cwd: &str) -> Option<Vec<Message>> {
    let mut file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut line = String::new();
    BufReader::new((&mut file).take(64 * 1024))
        .read_line(&mut line)
        .ok()?;
    let header: Value = serde_json::from_str(line.trim_start_matches('\u{feff}')).ok()?;
    if header["type"] != "session"
        || header["version"] != 3
        || !same_path(header["cwd"].as_str()?, cwd)
    {
        return None;
    }
    let bytes = meta.len().checked_sub(line.len() as u64)?;
    let offset = bytes.saturating_sub(TAIL);
    file.seek(SeekFrom::Start(line.len() as u64 + offset))
        .ok()?;
    let mut data = vec![0; bytes.min(TAIL) as usize];
    file.read_exact(&mut data).ok()?;
    // Never interpret a partial UTF-8 sequence or a fragment of an image as a row.
    let start = if offset == 0 {
        0
    } else {
        data.iter().position(|b| *b == b'\n')? + 1
    };
    let messages = branch(&data[start..])?;
    let after = path.metadata().ok()?;
    (meta.len() == after.len() && meta.modified().ok()? == after.modified().ok()?)
        .then_some(messages)
}

// Pi reopens at the final persisted entry. Follow its parent links backwards
// so an abandoned edit or a sibling fork can never be spliced into the preview.
fn branch(data: &[u8]) -> Option<Vec<Message>> {
    let mut want: Option<String> = None;
    let mut messages = Vec::new();
    let mut users = 0;
    for line in data
        .rsplit(|&b| b == b'\n')
        .filter(|s| !s.is_empty())
        .take(512)
    {
        let entry: Value = serde_json::from_slice(line).ok()?;
        let id = entry["id"].as_str()?;
        if want.as_deref().is_some_and(|expected| expected != id) {
            continue;
        }
        if entry["type"] == "message"
            && let Some(message) = super::project::message(&entry["message"], id)
        {
            users += usize::from(message.role == "user");
            messages.push(message);
        }
        let parent = entry.get("parentId")?;
        if parent.is_null() || messages.len() >= MAX_MESSAGES || users >= 3 {
            break;
        }
        want = Some(parent.as_str()?.to_owned());
    }
    messages.reverse();
    let mut steer = false;
    for m in &mut messages {
        m.steered = m.role == "user" && steer;
        steer = m.role == "toolResult" || m.steered;
    }
    // Prefer whole exchanges. A very long final tool sequence may contain
    // only the answer in this slice, which can still be shown on its own.
    let start = messages
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, m)| m.role == "user" && !m.steered)
        .take(2)
        .last()
        .map(|(i, _)| i)
        .or_else(|| {
            messages
                .iter()
                .rposition(|m| m.role == "assistant" && !m.text.is_empty())
        })?;
    Some(messages.split_off(start))
}
