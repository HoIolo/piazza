use std::{
    collections::{HashMap, hash_map::RandomState},
    hash::{BuildHasher, Hasher},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const SYNTHETIC_ID_BASE: u32 = 0x8000_0000;

#[derive(Clone, Debug)]
pub struct ControlledWindow {
    pub window_id: u32,
    pub app_name: String,
    pub title: String,
    pub active: bool,
    pub last_action: String,
    pub updated_at: u64,
    pub stream_error: Option<String>,
}

pub enum CuUpdate {
    Windows(Vec<ControlledWindow>),
    Frame { window_id: u32, png: Vec<u8> },
    Icon { window_id: u32, png: Vec<u8> },
    StopRequested,
}

pub enum CuCmd {
    Focus(u32),
    Unwatch(u32),
    Shutdown,
}

#[derive(Default)]
pub struct CuData {
    pub windows: HashMap<u32, ControlledWindow>,
    pub app_to_window: HashMap<String, u32>,
    pub last_stream_frame_ms: HashMap<u32, u64>,
}

pub fn runtime_dir() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PIAZZA_OCU_RUNTIME_DIR") {
        let dir = PathBuf::from(path);
        if dir.join("proxy.mjs").is_file() {
            return Some(dunce::simplified(&dir).to_path_buf());
        }
    }
    let exe = std::env::current_exe().ok()?;
    let pkg = exe.parent().unwrap_or(Path::new("."));
    [
        pkg.join("resources/ocu-runtime"),
        pkg.join("../Resources/ocu-runtime"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../src-tauri/resources/ocu-runtime"),
    ]
    .into_iter()
    .find(|dir| dir.join("proxy.mjs").is_file())
    .map(|dir| dunce::simplified(&dir).to_path_buf())
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub fn generate_token() -> String {
    let mut out = String::with_capacity(32);
    for idx in 0..4u64 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(idx);
        h.write_u64(now_ms());
        h.write_u32(std::process::id());
        out.push_str(&format!("{:08x}", h.finish() as u32));
    }
    out
}

pub fn synthetic_window_id(app_name: &str) -> u32 {
    let mut h = RandomState::new().build_hasher();
    for b in app_name.to_lowercase().as_bytes() {
        h.write_u8(*b);
    }
    SYNTHETIC_ID_BASE | ((h.finish() as u32) & 0x7fff_ffff)
}

pub fn sorted_windows(data: &CuData) -> Vec<ControlledWindow> {
    let mut list: Vec<ControlledWindow> = data.windows.values().cloned().collect();
    list.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| b.updated_at.cmp(&a.updated_at))
            .then_with(|| a.window_id.cmp(&b.window_id))
    });
    list
}

pub fn remove_window(data: &mut CuData, wid: u32) -> bool {
    let removed = data.windows.remove(&wid).is_some();
    data.last_stream_frame_ms.remove(&wid);
    data.app_to_window.retain(|_, &mut v| v != wid);
    removed
}

pub fn order_windows(windows: &[ControlledWindow], focused: Option<u32>) -> Vec<ControlledWindow> {
    let Some(pos) = focused.and_then(|id| windows.iter().position(|w| w.window_id == id)) else {
        return windows.to_vec();
    };
    let mut out = Vec::with_capacity(windows.len());
    out.push(windows[pos].clone());
    out.extend(
        windows
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != pos)
            .map(|(_, w)| w.clone()),
    );
    out
}

pub fn clear_synthetic_windows(
    data: &mut CuData,
    wid: u32,
    keys: &[&str],
) -> Option<ControlledWindow> {
    let normalized: Vec<String> = keys
        .iter()
        .map(|k| k.trim().to_lowercase())
        .filter(|k| !k.is_empty())
        .collect();
    let mut ids: Vec<u32> = normalized
        .iter()
        .filter_map(|k| data.app_to_window.get(k).copied())
        .filter(|&id| id != wid && id >= SYNTHETIC_ID_BASE)
        .collect();
    for (&id, win) in &data.windows {
        if id >= SYNTHETIC_ID_BASE
            && id != wid
            && normalized.iter().any(|k| win.app_name.to_lowercase() == *k)
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    let mut carried: Option<ControlledWindow> = None;
    for old in &ids {
        data.last_stream_frame_ms.remove(old);
        if let Some(removed) = data.windows.remove(old)
            && carried
                .as_ref()
                .is_none_or(|prev| removed.updated_at >= prev.updated_at)
        {
            carried = Some(removed);
        }
    }
    data.app_to_window.retain(|_, &mut v| !ids.contains(&v));
    for key in normalized {
        data.app_to_window.insert(key, wid);
    }
    carried
}
