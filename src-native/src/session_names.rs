use std::{
    collections::HashMap,
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::SystemTime,
};

#[derive(Clone, Default)]
struct Cursor {
    id: String,
    offset: u64,
    modified: Option<SystemTime>,
    name: Option<String>,
}

// Pi appends session_info anywhere in the JSONL stream. Index complete lines once,
// then only scan bytes added since the last sidebar refresh.
static NAMES: LazyLock<Mutex<HashMap<PathBuf, Cursor>>> = LazyLock::new(Mutex::default);

pub(super) fn latest(path: &Path, id: &str) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    let modified = meta.modified().ok();
    let mut cursor = NAMES.lock().ok()?.get(path).cloned().unwrap_or_default();
    if cursor.id != id
        || meta.len() < cursor.offset
        || (meta.len() == cursor.offset && cursor.modified != modified)
    {
        cursor = Cursor {
            id: id.to_owned(),
            ..Cursor::default()
        };
    }
    if meta.len() == cursor.offset {
        return cursor.name;
    }
    file.seek(SeekFrom::Start(cursor.offset)).ok()?;
    let mut reader = BufReader::with_capacity(128 * 1024, file.take(meta.len() - cursor.offset));
    let current = scan(&mut reader, &mut cursor).ok()?;
    cursor.modified = modified;
    NAMES.lock().ok()?.insert(path.to_owned(), cursor);
    current
}

fn scan(reader: &mut impl BufRead, cursor: &mut Cursor) -> io::Result<Option<String>> {
    let mut line = Vec::new();
    loop {
        line.clear();
        // Skip large message payloads (including screenshots) without allocating or parsing them.
        let mut len = (&mut *reader).take(512).read_until(b'\n', &mut line)?;
        if len == 0 {
            return Ok(cursor.name.clone());
        }
        let candidate = line.windows(14).any(|s| s == br#""session_info""#);
        let mut complete = line.last() == Some(&b'\n');
        if !complete && candidate {
            len += reader.read_until(b'\n', &mut line)?;
            complete = line.last() == Some(&b'\n');
        } else if !complete {
            loop {
                let buf = reader.fill_buf()?;
                if buf.is_empty() {
                    break;
                }
                // Most chunks of an image-heavy line have no newline. Let
                // slice::contains use its optimized byte search on those.
                let end = if buf.contains(&b'\n') {
                    buf.iter().position(|b| *b == b'\n')
                } else {
                    None
                };
                let n = end.map_or(buf.len(), |i| i + 1);
                len += n;
                reader.consume(n);
                if end.is_some() {
                    complete = true;
                    break;
                }
            }
        }
        let name = candidate.then(|| parse_name(&line)).flatten();
        if !complete {
            return Ok(name.unwrap_or_else(|| cursor.name.clone()));
        }
        cursor.offset += len as u64;
        if let Some(latest) = name {
            cursor.name = latest;
        }
    }
}

// None is an unrelated or incomplete entry. Some(None) clears a previous name.
fn parse_name(line: &[u8]) -> Option<Option<String>> {
    let entry = serde_json::from_slice::<serde_json::Value>(line).ok()?;
    if entry["type"] != "session_info" {
        return None;
    }
    Some(
        entry["name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn last_name_survives_large_messages_append_and_reopen() {
        let file = std::env::temp_dir().join(format!("piazza-name-{}.jsonl", std::process::id()));
        let record = |name: &str| format!("{{\"type\":\"session_info\",\"name\":\"{name}\"}}\n");
        let long = format!(
            "{{\"type\":\"message\",\"body\":\"{}\"}}\n",
            "图".repeat(80000)
        );
        std::fs::write(&file, record("原名") + &long + &record("改名") + &long).unwrap();
        assert_eq!(latest(&file, "id").as_deref(), Some("改名"));
        let mut out = File::options().append(true).open(&file).unwrap();
        let next = record("再次改名");
        out.write_all(&next.as_bytes()[..18]).unwrap();
        assert_eq!(latest(&file, "id").as_deref(), Some("改名"));
        out.write_all(&next.as_bytes()[18..]).unwrap();
        assert_eq!(latest(&file, "id").as_deref(), Some("再次改名"));
        NAMES.lock().unwrap().remove(&file);
        assert_eq!(latest(&file, "id").as_deref(), Some("再次改名"));
        out.write_all(record("").as_bytes()).unwrap();
        assert_eq!(latest(&file, "id"), None);
        drop(out);
        std::fs::remove_file(file).unwrap();
    }
}
