use std::path::{Path, PathBuf};

use cpui::Bitmap;

use super::tray::ComposerImage;
use crate::attachments;

pub(super) fn is_image_path(path: &Path) -> bool {
    path.is_file()
        && path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp"
            )
        })
}

pub(super) fn load_paths(paths: Vec<PathBuf>) -> Result<Vec<ComposerImage>, String> {
    paths
        .into_iter()
        .map(|path| {
            let raw = std::fs::read(&path).unwrap_or_default();
            let file = attachments::read_attachment(path.to_string_lossy().into_owned())?;
            if file.data.is_none() {
                return Err(format!("{} 不是支持的图片。", file.name));
            }
            Ok(ComposerImage {
                file,
                thumb: Bitmap::from_png(&raw).ok(),
                raw_bytes: raw,
            })
        })
        .collect()
}
