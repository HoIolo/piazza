use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

use crate::{
    config, data_dir,
    sessions::{ProjectGroup, SessionMeta},
};

#[cfg(test)]
mod tests;

type Ranks = HashMap<String, usize>;

/// Paths survive a project rescan, while list indices and session titles may change.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Order {
    pub(crate) pinned_projects: HashSet<String>,
    pub(crate) pinned_sessions: HashSet<String>,
    projects: Ranks,
    sessions: HashMap<String, Ranks>,
    #[serde(skip)]
    indices: HashMap<String, Vec<usize>>,
}

impl Order {
    fn path() -> Result<PathBuf, String> {
        Ok(data_dir::data_root()?.join("sidebar-order.json"))
    }

    pub(crate) fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        Self::path().map(Self::load_from).unwrap_or_default()
    }

    fn load_from(path: PathBuf) -> Self {
        let read = |file: &PathBuf| serde_json::from_value(config::read_json(file).ok()?).ok();
        read(&path)
            .or_else(|| read(&path.with_extension("json.bak")))
            .unwrap_or_default()
    }

    pub(crate) fn save(&self) -> Result<(), String> {
        if cfg!(test) {
            return Ok(());
        }
        self.save_to(Self::path()?)
    }

    fn save_to(&self, path: PathBuf) -> Result<(), String> {
        let data = serde_json::to_value(self).map_err(|e| e.to_string())?;
        config::write_json(&path, &data)
    }

    /// Assign a rank once. A rescan is sorted by activity and must not
    /// implicitly reorder folders when a session receives another message.
    pub(crate) fn remember_projects(&mut self, groups: &[ProjectGroup]) -> bool {
        let start = self.projects.len();
        let mut next = self
            .projects
            .values()
            .max()
            .map_or(0, |n| n.saturating_add(1));
        for group in groups {
            if !self.projects.contains_key(&group.cwd) {
                self.projects.insert(group.cwd.clone(), next);
                next = next.saturating_add(1);
            }
        }
        start != self.projects.len()
    }

    pub(crate) fn projects(&self, groups: &[ProjectGroup], hidden: &HashSet<String>) -> Vec<usize> {
        let mut indices: Vec<_> = (0..groups.len())
            .filter(|&i| !hidden.contains(&groups[i].cwd))
            .collect();
        if !self.projects.is_empty() || !self.pinned_projects.is_empty() {
            // Unranked folders follow manually ordered ones.
            indices.sort_by_cached_key(|&i| {
                let cwd = &groups[i].cwd;
                (
                    !self.pinned_projects.contains(cwd),
                    self.projects.get(cwd).copied().unwrap_or(usize::MAX),
                )
            });
        }
        indices
    }

    fn sorted_indices(&self, group: &ProjectGroup) -> Vec<usize> {
        let mut items: Vec<_> = (0..group.sessions.len()).collect();
        let ranks = self.sessions.get(&group.cwd);
        if ranks.is_none() && self.pinned_sessions.is_empty() {
            items.sort_by_key(|&i| Reverse(group.sessions[i].created_ms));
        } else {
            items.sort_by_cached_key(|&i| {
                let s = &group.sessions[i];
                (
                    !self.pinned_sessions.contains(&s.path),
                    ranks.and_then(|r| r.get(&s.path)).copied(),
                    Reverse(s.created_ms),
                )
            });
        }
        items
    }

    pub(crate) fn invalidate_sessions(&mut self) {
        self.indices.clear();
    }

    /// Reuse row indices while the scan is unchanged, reading titles from the live list.
    pub(super) fn visible<'a>(
        &mut self,
        group: &'a ProjectGroup,
        limit: usize,
    ) -> Vec<&'a SessionMeta> {
        if self
            .indices
            .get(&group.cwd)
            .is_none_or(|v| v.len() != group.sessions.len())
        {
            self.indices
                .insert(group.cwd.clone(), self.sorted_indices(group));
        }
        self.indices[&group.cwd]
            .iter()
            .take(limit)
            .map(|&i| &group.sessions[i])
            .collect()
    }

    pub(super) fn sessions<'a>(&self, group: &'a ProjectGroup) -> Vec<&'a SessionMeta> {
        self.sorted_indices(group)
            .into_iter()
            .map(|i| &group.sessions[i])
            .collect()
    }

    /// The caller passes the complete list, including sessions behind “展开显示”.
    pub(crate) fn reorder(
        &mut self,
        cwd: Option<&str>,
        mut paths: Vec<String>,
        from: &str,
        to: &str,
    ) -> bool {
        let index = |key: &str| paths.iter().position(|s| s == key);
        let (Some(src), Some(dst)) = (index(from), index(to)) else {
            return false;
        };
        if src == dst {
            return false;
        }
        let moved = paths.remove(src);
        paths.insert(dst, moved);
        let ranks = paths
            .into_iter()
            .enumerate()
            .map(|(i, path)| (path, i))
            .collect();
        if let Some(cwd) = cwd {
            self.indices.remove(cwd);
            self.sessions.insert(cwd.to_owned(), ranks);
        } else {
            self.projects = ranks;
        }
        true
    }
}
