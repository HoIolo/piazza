use std::collections::HashMap;

use cpui::Waker;

use crate::{
    background::Job,
    chat_ui::file_change_collect::FileChange,
    git::{self, FileDigest},
};

type Snapshot = Option<HashMap<String, FileDigest>>;

/// Tracks turn-scoped Git workspace deltas asynchronously (Codex `turn/diff/updated` style)
/// so files edited via `bash`, scripts, or any tool still surface in `FileChangeCard`.
#[derive(Default)]
pub struct TurnDiffTracker {
    turn_key: Option<u64>,
    before: Option<HashMap<String, FileDigest>>,
    pending_before: Option<Job<Snapshot>>,
    pending_after: Option<Job<Snapshot>>,
    awaiting_after_cwd: Option<String>,
    last_waker: Option<Waker>,
}

impl TurnDiffTracker {
    pub fn begin_turn(&mut self, cwd: &str, turn_key: u64, waker: Option<Waker>) {
        self.clear();
        if cwd.is_empty() {
            return;
        }
        let Some(wake) = waker.or_else(|| self.last_waker.clone()) else {
            return;
        };
        self.last_waker = Some(wake.clone());
        self.turn_key = Some(turn_key);
        let dir = cwd.to_owned();
        self.pending_before = Some(Job::run(wake, move || Ok(git::workspace_snapshot(&dir))));
    }

    pub fn end_turn(&mut self, cwd: &str, waker: Option<Waker>) {
        if self.turn_key.is_none() || cwd.is_empty() {
            return;
        }
        if let Some(wake) = waker {
            self.last_waker = Some(wake);
        }
        if self.before.is_some() {
            self.spawn_after(cwd);
        } else if self.pending_before.is_some() {
            self.awaiting_after_cwd = Some(cwd.to_owned());
        }
    }

    pub fn clear(&mut self) {
        self.turn_key = None;
        self.before = None;
        self.pending_before = None;
        self.pending_after = None;
        self.awaiting_after_cwd = None;
    }

    pub fn poll(&mut self) -> Option<(u64, Vec<FileChange>)> {
        if let Some(res) = self.pending_before.as_ref().and_then(Job::poll) {
            self.pending_before = None;
            if let Ok(Some(snap)) = res {
                self.before = Some(snap);
                if let Some(cwd) = self.awaiting_after_cwd.take() {
                    self.spawn_after(&cwd);
                }
            } else {
                self.clear();
            }
        }
        if let Some(res) = self.pending_after.as_ref().and_then(Job::poll) {
            self.pending_after = None;
            let key = self.turn_key.take()?;
            let before = self.before.take()?;
            if let Ok(Some(after)) = res {
                let delta = compute_turn_delta(&before, &after);
                if !delta.is_empty() {
                    return Some((key, delta));
                }
            }
        }
        None
    }

    fn spawn_after(&mut self, cwd: &str) {
        let Some(wake) = self.last_waker.clone() else {
            self.clear();
            return;
        };
        let dir = cwd.to_owned();
        self.pending_after = Some(Job::run(wake, move || Ok(git::workspace_snapshot(&dir))));
    }
}

/// Computes files created or modified during a single turn while ignoring untouched dirty files.
pub fn compute_turn_delta(
    before: &HashMap<String, FileDigest>,
    after: &HashMap<String, FileDigest>,
) -> Vec<FileChange> {
    let mut changes = Vec::new();
    for (path, cur) in after {
        match before.get(path) {
            None => changes.push(FileChange {
                path: path.clone(),
                additions: cur.additions,
                deletions: cur.deletions,
            }),
            Some(prev) if prev != cur => {
                let (additions, deletions) = match (
                    prev.additions,
                    prev.deletions,
                    cur.additions,
                    cur.deletions,
                ) {
                    (Some(a0), Some(d0), Some(a1), Some(d1))
                        if a1 >= a0 && d1 >= d0 && (a1 > a0 || d1 > d0) =>
                    {
                        (Some(a1 - a0), Some(d1 - d0))
                    }
                    _ => (cur.additions, cur.deletions),
                };
                changes.push(FileChange {
                    path: path.clone(),
                    additions,
                    deletions,
                });
            }
            Some(_) => {}
        }
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(status: &str, add: u32, del: u32, size: u64, mtime: u128) -> FileDigest {
        FileDigest {
            status: status.into(),
            additions: Some(add),
            deletions: Some(del),
            size,
            mtime_nanos: mtime,
        }
    }

    #[test]
    fn turn_delta_ignores_untouched_dirty_files_and_tracks_new_and_incremental_edits() {
        let mut before = HashMap::new();
        before.insert("old_dirty.rs".into(), digest(" M", 10, 2, 400, 100));
        before.insert("touched_again.rs".into(), digest(" M", 4, 1, 200, 100));

        let mut after = HashMap::new();
        after.insert("old_dirty.rs".into(), digest(" M", 10, 2, 400, 100));
        after.insert("touched_again.rs".into(), digest(" M", 12, 3, 280, 200));
        after.insert("brand_new.rs".into(), digest("??", 42, 0, 900, 300));

        let delta = compute_turn_delta(&before, &after);
        assert_eq!(delta.len(), 2);
        assert_eq!(delta[0].path, "brand_new.rs");
        assert_eq!((delta[0].additions, delta[0].deletions), (Some(42), Some(0)));
        assert_eq!(delta[1].path, "touched_again.rs");
        assert_eq!((delta[1].additions, delta[1].deletions), (Some(8), Some(2)));
    }
}
