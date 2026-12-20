use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 512 * 1024;
const MAX_DETAIL_CHARS: usize = 4096;

fn log_path() -> Option<PathBuf> {
    Some(
        crate::data_dir::data_root()
            .ok()?
            .join("orchestration")
            .join("diagnostics.log"),
    )
}

pub(super) fn record(component: &str, context: &str, detail: &str) {
    let trimmed = detail.trim();
    if trimmed.is_empty() {
        return;
    }
    let Some(path) = log_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::metadata(&path).is_ok_and(|meta| meta.len() >= MAX_LOG_BYTES) {
        let backup = path.with_extension("log.1");
        let _ = fs::remove_file(&backup);
        let _ = fs::rename(&path, &backup);
    }
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) else {
        return;
    };
    let ts_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let clipped: String = trimmed.chars().take(MAX_DETAIL_CHARS).collect();
    let _ = writeln!(file, "[{ts_ms}] [{component}] {context}\n{clipped}\n---");
}
