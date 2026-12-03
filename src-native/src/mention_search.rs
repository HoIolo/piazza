use std::{
    collections::VecDeque,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};

use cpui::Waker;

use crate::files::{self, FileHit};

const SKIP: &str = ".git node_modules target dist build out .next .nuxt vendor __pycache__ .venv venv .cache coverage";

#[derive(Default)]
pub struct MentionSearch {
    cwd: String,
    query: String,
    active: bool,
    hits: Vec<FileHit>,
    loading: bool,
    seq: Arc<AtomicU64>,
    pending: Option<(u64, Receiver<Vec<FileHit>>)>,
}

impl MentionSearch {
    pub fn hits(&self) -> &[FileHit] {
        &self.hits
    }

    pub fn loading(&self) -> bool {
        self.loading
    }

    pub fn clear(&mut self) {
        if !self.active && self.hits.is_empty() && self.pending.is_none() {
            return;
        }
        (self.active, self.loading, self.pending) = (false, false, None);
        (self.cwd.clear(), self.query.clear(), self.hits.clear());
        self.seq.fetch_add(1, Ordering::Relaxed);
    }

    pub fn sync(&mut self, cwd: &str, query: &str, open: bool, waker: &Waker) {
        if !open || cwd.is_empty() {
            return;
        }
        if let Some((token, rx)) = &self.pending {
            match rx.try_recv() {
                Ok(hits) => {
                    if *token == self.seq.load(Ordering::Relaxed) {
                        (self.hits, self.loading) = (hits, false);
                    }
                    self.pending = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => (self.loading, self.pending) = (false, None),
            }
        }
        let just_opened = !self.active;
        if !just_opened && self.cwd == cwd && self.query == query {
            return;
        }
        (self.active, self.loading) = (true, true);
        (self.cwd, self.query) = (cwd.to_owned(), query.to_owned());
        let my_gen = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let (seq, dir, q, wake) = (
            Arc::clone(&self.seq),
            self.cwd.clone(),
            self.query.clone(),
            waker.clone(),
        );
        let delay = if just_opened || q.is_empty() { 0 } else { 120 };
        let (tx, rx) = mpsc::channel();
        self.pending = Some((my_gen, rx));
        std::thread::spawn(move || {
            if delay > 0 {
                std::thread::sleep(Duration::from_millis(delay));
                if seq.load(Ordering::Relaxed) != my_gen {
                    return;
                }
            }
            let res = if q.trim().is_empty() {
                search_shallow_bfs(&dir, 8)
            } else {
                files::search_files(&dir, &q, 8)
            };
            if seq.load(Ordering::Relaxed) == my_gen && tx.send(res).is_ok() {
                wake.wake();
            }
        });
    }
}

/// Fast level-order (BFS) scan for empty query: finds root/shallow files in ~1ms even on large directories.
pub fn search_shallow_bfs(cwd: &str, limit: usize) -> Vec<FileHit> {
    let root = Path::new(cwd);
    if !root.is_dir() || limit == 0 {
        return Vec::new();
    }
    let deadline = Instant::now() + Duration::from_millis(35);
    let mut queue = VecDeque::from([(root.to_path_buf(), 0usize)]);
    let mut hits: Vec<(usize, FileHit)> = Vec::new();
    let (mut visited, mut done_depth) = (0usize, None);
    while let Some((dir, depth)) = queue.pop_front() {
        if done_depth.is_some_and(|d| depth > d) || visited >= 2_000 || Instant::now() >= deadline {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            visited += 1;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || SKIP.split(' ').any(|s| s == name) {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() && done_depth.is_none() && depth < 3 {
                queue.push_back((path, depth + 1));
            } else if kind.is_file() {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let dir = rel
                    .rsplit_once('/')
                    .map(|(d, _)| d.to_owned())
                    .unwrap_or_default();
                hits.push((
                    depth,
                    FileHit {
                        path: rel,
                        name,
                        dir,
                    },
                ));
                if hits.len() >= limit && done_depth.is_none() {
                    done_depth = Some(depth);
                }
            }
            if visited >= 2_000 {
                break;
            }
        }
    }
    hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.path.cmp(&b.1.path)));
    hits.into_iter().take(limit).map(|(_, h)| h).collect()
}
