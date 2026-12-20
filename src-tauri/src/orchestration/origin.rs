use serde::{Deserialize, Serialize};

use super::model::bounded;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Origin {
    Conversation { session_id: String },
    Workspace { path: String },
    Source { source_id: i64, thread_id: String },
}

impl Origin {
    pub(super) fn validated(self) -> Result<Self, String> {
        match self {
            Self::Conversation { session_id } => {
                bounded("会话 ID", &session_id, 256)?;
                Ok(Self::Conversation { session_id })
            }
            Self::Workspace { path } => Ok(Self::Workspace {
                path: workspace_path(&path)?,
            }),
            Self::Source {
                source_id,
                thread_id,
            } => {
                if source_id < 1 {
                    return Err("事件源 ID 无效".into());
                }
                bounded("线程 ID", &thread_id, 256)?;
                Ok(Self::Source {
                    source_id,
                    thread_id,
                })
            }
        }
    }

    pub(crate) fn chat_id(&self) -> Option<&str> {
        match self {
            Self::Conversation { session_id } => Some(session_id.as_str()),
            _ => None,
        }
    }
}

pub(super) fn workspace_path(path: &str) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err("请选择工作目录".into());
    }
    let canonical =
        dunce::canonicalize(path).map_err(|error| format!("无法打开工作目录：{error}"))?;
    if !canonical.is_dir() {
        return Err("工作目录必须是文件夹".into());
    }
    canonical
        .into_os_string()
        .into_string()
        .map_err(|_| "工作目录无法表示为 UTF-8".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchestration::{store::Store, tests::draft};

    #[test]
    fn workspace_plans_use_canonical_paths_and_require_matching_directories() {
        let root = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let mut store = Store::open(root.path()).unwrap();
        let mut input = draft(root.path(), "workspace");
        let origin = Origin::Workspace {
            path: root.path().join(".").to_string_lossy().into_owned(),
        };
        input.origin = origin.clone();
        let run = store.create(input.clone().validated().unwrap()).unwrap();
        assert_eq!(store.list(origin.validated().unwrap()).unwrap(), [run.id]);

        input.workspace = other.path().to_string_lossy().into_owned();
        assert!(input.validated().is_err());
    }
}
