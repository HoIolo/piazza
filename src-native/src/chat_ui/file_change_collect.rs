use std::collections::HashMap;

use serde_json::Value;

use super::{
    exchange_tools::effective_segments,
    types::{Message, ToolExec},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
}

const MUTATING_TOOLS: [&str; 12] = [
    "edit",
    "write",
    "multi_edit",
    "apply_patch",
    "create",
    "write_file",
    "edit_file",
    "create_file",
    "patch_file",
    "replace_file_content",
    "multi_replace_file_content",
    "notebook_edit",
];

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
        for key in [
            "file_path",
            "filePath",
            "TargetFile",
            "target_file",
            "path",
            "file",
        ] {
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

fn patch_text_from_args(args_json: &str) -> Option<String> {
    let val = serde_json::from_str::<Value>(args_json).ok()?;
    if let Some(s) = val.as_str() {
        return Some(s.to_owned());
    }
    let obj = val.as_object()?;
    for key in ["input", "patch", "diff"] {
        if let Some(s) = obj.get(key).and_then(Value::as_str)
            && !s.trim().is_empty()
        {
            return Some(s.to_owned());
        }
    }
    None
}

/// Parses Codex `apply_patch` blocks (`*** Update/Add/Delete File: ...`) and multi-file
/// unified `diff --git a/... b/...` payloads into per-file change summaries.
pub fn extract_patch_changes(patch: &str, cwd: &str) -> Vec<FileChange> {
    if patch.contains("*** Update File:")
        || patch.contains("*** Add File:")
        || patch.contains("*** Delete File:")
    {
        return parse_codex_patch(patch, cwd);
    }
    if patch.contains("diff --git ") {
        return parse_unified_diff(patch, cwd);
    }
    Vec::new()
}

fn parse_codex_patch(patch: &str, cwd: &str) -> Vec<FileChange> {
    let mut out: Vec<FileChange> = Vec::new();
    let mut current: Option<(String, u32, u32)> = None;
    let flush = |cur: &mut Option<(String, u32, u32)>, out: &mut Vec<FileChange>| {
        if let Some((path, add, del)) = cur.take() {
            out.push(FileChange {
                path: relativize(&path, cwd),
                additions: Some(add),
                deletions: Some(del),
            });
        }
    };
    for line in patch.lines() {
        if let Some(path) = line
            .strip_prefix("*** Update File: ")
            .or_else(|| line.strip_prefix("*** Add File: "))
            .or_else(|| line.strip_prefix("*** Delete File: "))
        {
            flush(&mut current, &mut out);
            let clean = path.trim();
            if !clean.is_empty() {
                current = Some((clean.to_owned(), 0, 0));
            }
        } else if let Some(moved) = line.strip_prefix("*** Move to: ") {
            if let Some((path, _, _)) = current.as_mut() {
                let clean = moved.trim();
                if !clean.is_empty() {
                    *path = clean.to_owned();
                }
            }
        } else if line.starts_with("*** End Patch") {
            flush(&mut current, &mut out);
        } else if let Some((_, add, del)) = current.as_mut() {
            if line.starts_with('+') {
                *add += 1;
            } else if line.starts_with('-') {
                *del += 1;
            }
        }
    }
    flush(&mut current, &mut out);
    out
}

fn parse_unified_diff(diff: &str, cwd: &str) -> Vec<FileChange> {
    let mut out: Vec<FileChange> = Vec::new();
    let mut current: Option<(String, u32, u32, bool)> = None;
    let flush = |cur: &mut Option<(String, u32, u32, bool)>, out: &mut Vec<FileChange>| {
        if let Some((path, add, del, _)) = cur.take() {
            out.push(FileChange {
                path: relativize(&path, cwd),
                additions: Some(add),
                deletions: Some(del),
            });
        }
    };
    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            flush(&mut current, &mut out);
            let path = rest
                .split(" b/")
                .nth(1)
                .map(str::trim)
                .unwrap_or("")
                .trim_matches('"');
            if !path.is_empty() {
                current = Some((path.to_owned(), 0, 0, false));
            }
        } else if let Some((_, add, del, in_hunk)) = current.as_mut() {
            if line.starts_with("@@") {
                *in_hunk = true;
            } else if line.starts_with("--- ") || line.starts_with("+++ ") {
                continue;
            } else if *in_hunk {
                if line.starts_with('+') {
                    *add += 1;
                } else if line.starts_with('-') {
                    *del += 1;
                }
            }
        }
    }
    flush(&mut current, &mut out);
    out
}

pub fn relativize(path: &str, cwd: &str) -> String {
    let norm_path = path.replace('\\', "/");
    let norm_path = norm_path.strip_prefix("//?/").unwrap_or(&norm_path);
    let norm_cwd = cwd.replace('\\', "/");
    let norm_cwd = norm_cwd.strip_prefix("//?/").unwrap_or(&norm_cwd);
    let trimmed_cwd = norm_cwd.trim_end_matches('/');
    if !trimmed_cwd.is_empty() {
        #[cfg(windows)]
        let matches = norm_path.len() > trimmed_cwd.len()
            && norm_path[..trimmed_cwd.len()].eq_ignore_ascii_case(trimmed_cwd)
            && norm_path.as_bytes().get(trimmed_cwd.len()) == Some(&b'/');
        #[cfg(not(windows))]
        let matches = norm_path
            .strip_prefix(trimmed_cwd)
            .is_some_and(|rest| rest.starts_with('/'));
        if matches {
            return norm_path[trimmed_cwd.len() + 1..]
                .trim_start_matches('/')
                .to_owned();
        }
    }
    norm_path.trim_start_matches("./").to_owned()
}

pub fn split_path(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(idx) => (&path[..=idx], &path[idx + 1..]),
        None => ("", path),
    }
}

fn push_change(order: &mut Vec<String>, by_path: &mut HashMap<String, FileChange>, ch: FileChange) {
    if let Some(prev) = by_path.get_mut(&ch.path) {
        prev.additions = match (prev.additions, ch.additions) {
            (Some(x), Some(y)) => Some(x + y),
            (Some(x), None) => Some(x),
            (None, Some(y)) => Some(y),
            (None, None) => None,
        };
        prev.deletions = match (prev.deletions, ch.deletions) {
            (Some(x), Some(y)) => Some(x + y),
            (Some(x), None) => Some(x),
            (None, Some(y)) => Some(y),
            (None, None) => None,
        };
    } else {
        order.push(ch.path.clone());
        by_path.insert(ch.path.clone(), ch);
    }
}

/// Aggregates unique mutated files in one exchange across edit/write tools and multi-file patches.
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
            let multi = if !exec.diff.is_empty() {
                extract_patch_changes(&exec.diff, cwd)
            } else {
                Vec::new()
            };
            let multi = if multi.is_empty() {
                patch_text_from_args(&exec.args_json)
                    .map(|p| extract_patch_changes(&p, cwd))
                    .unwrap_or_default()
            } else {
                multi
            };
            if !multi.is_empty() {
                for ch in multi {
                    push_change(&mut order, &mut by_path, ch);
                }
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
            push_change(
                &mut order,
                &mut by_path,
                FileChange {
                    path: rel,
                    additions: add,
                    deletions: del,
                },
            );
        }
    }
    order
        .into_iter()
        .filter_map(|p| by_path.remove(&p))
        .collect()
}

/// Merges tool-collected file changes with turn-level Git workspace deltas (capturing bash/script edits).
pub fn merge_file_changes(
    tool_changes: Vec<FileChange>,
    turn_git_changes: &[FileChange],
) -> Vec<FileChange> {
    if turn_git_changes.is_empty() {
        return tool_changes;
    }
    let mut order: Vec<String> = Vec::with_capacity(tool_changes.len() + turn_git_changes.len());
    let mut by_path: HashMap<String, FileChange> = HashMap::new();
    for ch in tool_changes {
        order.push(ch.path.clone());
        by_path.insert(ch.path.clone(), ch);
    }
    for git_ch in turn_git_changes {
        if let Some(prev) = by_path.get_mut(&git_ch.path) {
            if prev.additions.is_none() && git_ch.additions.is_some() {
                prev.additions = git_ch.additions;
            }
            if prev.deletions.is_none() && git_ch.deletions.is_some() {
                prev.deletions = git_ch.deletions;
            }
        } else {
            order.push(git_ch.path.clone());
            by_path.insert(git_ch.path.clone(), git_ch.clone());
        }
    }
    order
        .into_iter()
        .filter_map(|p| by_path.remove(&p))
        .collect()
}
