use std::collections::HashMap;

use serde_json::Value;

use super::{
    exchange_tools::effective_segments,
    types::{Message, ToolExec},
};

#[derive(Clone, Debug)]
pub struct FileChange {
    pub path: String,
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
}

const MUTATING_TOOLS: [&str; 5] = ["edit", "write", "multi_edit", "apply_patch", "create"];

pub fn count_diff_lines(diff: &str) -> (u32, u32) {
    let (mut add, mut del, mut in_hunk) = (0u32, 0u32, false);
    for line in diff.lines() {
        if line.is_empty() || line.starts_with("diff ") {
            in_hunk = false;
        }
        if line.starts_with("@@") {
            in_hunk = true;
            continue;
        }
        if line.starts_with("--- ") || line.starts_with("+++ ") {
            continue;
        }
        if in_hunk {
            if line.starts_with('+') {
                add += 1;
            } else if line.starts_with('-') {
                del += 1;
            }
        }
    }
    (add, del)
}

fn path_from_args(args_json: &str, fallback_summary: &str) -> Option<String> {
    if let Ok(val) = serde_json::from_str::<Value>(args_json)
        && let Some(obj) = val.as_object()
    {
        for key in ["file_path", "filePath", "path", "file"] {
            if let Some(s) = obj.get(key).and_then(Value::as_str).map(str::trim)
                && !s.is_empty()
            {
                return Some(s.to_owned());
            }
        }
    }
    let s = fallback_summary.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

pub fn relativize(path: &str, cwd: &str) -> String {
    let norm_path = path.replace('\\', "/");
    let norm_cwd = cwd.replace('\\', "/");
    let trimmed_cwd = norm_cwd.trim_end_matches('/');
    if !trimmed_cwd.is_empty()
        && let Some(rest) = norm_path.strip_prefix(trimmed_cwd)
        && let Some(rel) = rest.strip_prefix('/')
    {
        return rel.to_owned();
    }
    norm_path.trim_start_matches("./").to_owned()
}

pub fn split_path(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(idx) => (&path[..=idx], &path[idx + 1..]),
        None => ("", path),
    }
}

/// Exact port of React `exchangeFileChanges`: aggregates unique mutated files in one exchange.
pub fn exchange_file_changes(
    messages: &[&Message],
    tools: &HashMap<String, ToolExec>,
    cwd: &str,
) -> Vec<FileChange> {
    let mut order: Vec<String> = Vec::new();
    let mut by_path: HashMap<String, FileChange> = HashMap::new();
    for msg in messages {
        for seg in effective_segments(msg) {
            if seg.kind != "toolCall" {
                continue;
            }
            let Some(exec) = tools.get(&seg.id) else {
                continue;
            };
            if !MUTATING_TOOLS.contains(&exec.name.as_str()) || exec.is_error {
                continue;
            }
            let Some(raw) = path_from_args(&exec.args_json, &exec.summary) else {
                continue;
            };
            let rel = relativize(&raw, cwd);
            let (add, del) = if !exec.diff.is_empty() {
                let (a, d) = count_diff_lines(&exec.diff);
                (Some(a), Some(d))
            } else {
                (exec.additions, exec.deletions)
            };
            if let Some(prev) = by_path.get_mut(&rel) {
                prev.additions = prev.additions.zip(add).map(|(x, y)| x + y);
                prev.deletions = prev.deletions.zip(del).map(|(x, y)| x + y);
            } else {
                order.push(rel.clone());
                by_path.insert(
                    rel.clone(),
                    FileChange {
                        path: rel,
                        additions: add,
                        deletions: del,
                    },
                );
            }
        }
    }
    order
        .into_iter()
        .filter_map(|p| by_path.remove(&p))
        .collect()
}
