use std::{
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};

use crate::{
    chat_ui::types::{MessageImage, ToolExec},
    image_lightbox::{self, LightboxImage},
};

use super::{MAX_IMAGE_BYTES, resolve_local_path};

#[derive(Clone)]
pub(super) enum Source {
    File(PathBuf),
    Read(Arc<String>),
}

impl Source {
    pub fn open(&self, src: &str) {
        match self {
            Self::File(path) => {
                super::open_image_in_lightbox(path);
            }
            Self::Read(data) => {
                let Some((raw_bytes, bitmap)) = image_lightbox::decode(data) else {
                    return;
                };
                let name = resolve_local_path(src, "")
                    .and_then(|r| r.abs.file_name().map(|s| s.to_string_lossy().into_owned()))
                    .unwrap_or_else(|| "image.png".to_owned());
                image_lightbox::open(
                    vec![LightboxImage {
                        name,
                        bitmap,
                        raw_bytes,
                    }],
                    0,
                );
            }
        }
    }
}

#[derive(Hash, PartialEq, Eq)]
pub(super) enum ImageId {
    File(PathBuf, u64, u128),
    Read(usize),
}

pub(super) fn resolve(src: &str, cwd: &str, reads: &[&ToolExec]) -> Option<(ImageId, Source)> {
    let path = resolve_local_path(src, cwd)?.abs;
    if let Ok(meta) = path.metadata() {
        if !meta.is_file() || !(1..=MAX_IMAGE_BYTES).contains(&meta.len()) {
            return None;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        return Some((
            ImageId::File(path.clone(), meta.len(), modified),
            Source::File(path),
        ));
    }

    // A tool may have worked outside the chat's cwd. Only reuse an image
    // already returned in this turn, never search other directories on disk.
    if reads.is_empty() || src.trim().starts_with("file://") {
        return None;
    }
    let relative = resolve_local_path(src, "")?.abs;
    let image = matching_read(&relative, reads)?;
    let data = crate::history_images::resolve(image);
    if data.is_empty() || data.len() as u64 > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
        return None;
    }
    Some((
        ImageId::Read(Arc::as_ptr(&data) as usize),
        Source::Read(data),
    ))
}

fn matching_read<'a>(relative: &Path, reads: &[&'a ToolExec]) -> Option<&'a MessageImage> {
    if relative.file_name().is_none()
        || relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    let mut found: Option<(PathBuf, &MessageImage)> = None;
    #[cfg(windows)]
    let relative = PathBuf::from(relative.as_os_str().to_ascii_lowercase());
    for tool in reads.iter().rev() {
        let Ok(args) = serde_json::from_str::<serde_json::Value>(&tool.args_json) else {
            continue;
        };
        let Some(path) = ["path", "file_path", "filePath"]
            .iter()
            .find_map(|k| args[*k].as_str())
        else {
            continue;
        };
        #[cfg(windows)]
        let path = path.to_ascii_lowercase();
        let path = Path::new(&path);
        if !path.ends_with(&relative) {
            continue;
        }
        if let Some((previous, _)) = &found {
            if previous != path {
                return None; // Two different files could match the same relative link.
            }
        } else {
            found = Some((path.to_owned(), tool.images.first()?));
        }
    }
    found.map(|(_, image)| image)
}
