use crate::chat::same_path;
use serde_json::Value;
use std::{
    env, fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

fn local(path: &Path) -> bool {
    dunce::canonicalize(path).ok().as_deref() == Some(path)
}

fn copy_matches(path: &Path, cwd: &str, label: &str) -> Option<bool> {
    let mut reader = BufReader::new(fs::File::open(path).ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let header: Value = serde_json::from_str(line.trim_start_matches('\u{feff}')).ok()?;
    if header["type"] != "session" || !same_path(header["cwd"].as_str()?, cwd) {
        return None;
    }
    let mut matches = false;
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 {
            return Some(matches);
        }
        if line.contains("\"session_info\"") {
            let entry: Value = serde_json::from_str(&line).ok()?;
            if entry["type"] == "session_info" {
                matches = entry["name"] == label;
            }
        }
    }
}

pub(super) fn copies() -> (String, [String; 2]) {
    let temp = PathBuf::from(env::var_os("USERPROFILE").unwrap()).join("AppData/Local/Temp");
    let root = PathBuf::from(env::var_os("PIAZZA_DATA_DIR").expect("benchmark root required"));
    assert!(root.parent() == Some(temp.as_path()) && local(&root));
    let name = root.file_name().unwrap().to_string_lossy();
    let suffix = name.strip_prefix("PiazzaRealBench-").expect("unsafe root");
    assert!(!suffix.is_empty());
    let workspace = root.join("Workspace");
    let sessions = root.join("agent/sessions");
    assert!(workspace.is_dir() && local(&workspace) && local(&sessions));
    let cwd = workspace.to_str().unwrap();
    let mut files = [None, None];
    for entry in sessions.read_dir().unwrap() {
        let dir = entry.unwrap().path();
        if !dir.is_dir() || !local(&dir) {
            continue;
        }
        for item in dir.read_dir().unwrap().flatten() {
            let path = item.path();
            if !path.is_file() || path.extension().is_none_or(|s| s != "jsonl") || !local(&path) {
                continue;
            }
            let (slot, label) = match item.metadata().unwrap().len() {
                300_000_000..=550_000_000 => (0, "Bench A"),
                100_000..=4_000_000 => (1, "Bench B"),
                _ => continue,
            };
            if copy_matches(&path, cwd, label) == Some(true) {
                assert!(files[slot].is_none(), "ambiguous benchmark copy");
                files[slot] = Some(path.to_str().unwrap().to_owned());
            }
        }
    }
    (
        cwd.to_owned(),
        files.map(|f| f.expect("missing benchmark copy")),
    )
}
