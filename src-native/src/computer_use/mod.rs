mod helper;
mod helper_events;
mod model;
mod preview;
mod preview_bar;
mod preview_card;
mod service;
mod telemetry;
#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    sync::mpsc::Receiver,
    thread::JoinHandle,
};

use cpui::{Bitmap, Ui, Waker};
use tokio::sync::mpsc as async_mpsc;

pub use model::ControlledWindow;
use model::{CuCmd, CuUpdate};

pub fn apply_env(command: &mut tokio::process::Command) {
    let (enabled, cursor) = crate::config::computer_use_settings();
    command.env("PIAZZA_OCU_ENABLED", if enabled { "1" } else { "0" });
    command.env("PIAZZA_OCU_VISUAL_CURSOR", if cursor { "1" } else { "0" });
    if !enabled {
        return;
    }
    #[cfg(windows)]
    if let Ok(settings) = crate::config::settings_path() {
        command.env("PIAZZA_CUA_CURSOR_SETTINGS", settings);
    }
    if let Some(dir) = model::runtime_dir() {
        command.env("PIAZZA_OCU_RUNTIME_DIR", dir);
    }
    if let Some((port, token)) = service::endpoint() {
        command.env("PIAZZA_OCU_EVENT_PORT", port.to_string());
        command.env("PIAZZA_OCU_EVENT_TOKEN", token);
    }
}

pub struct ComputerUse {
    pub windows: Vec<ControlledWindow>,
    pub frames: HashMap<u32, Bitmap>,
    pub icons: HashMap<u32, Bitmap>,
    pub preview_open: bool,
    pub expanded: bool,
    pub focused_id: Option<u32>,
    pub position: Option<(f32, f32)>,
    pub dragging: bool,
    pub drag_origin: (f32, f32),
    pub drag_start_pos: (f32, f32),
    cmds: Option<async_mpsc::UnboundedSender<CuCmd>>,
    updates: Option<Receiver<CuUpdate>>,
    thread: Option<JoinHandle<()>>,
}

impl Default for ComputerUse {
    fn default() -> Self {
        Self {
            windows: Vec::new(),
            frames: HashMap::new(),
            icons: HashMap::new(),
            preview_open: true,
            expanded: false,
            focused_id: None,
            position: None,
            dragging: false,
            drag_origin: (0.0, 0.0),
            drag_start_pos: (0.0, 0.0),
            cmds: None,
            updates: None,
            thread: None,
        }
    }
}

impl ComputerUse {
    pub fn ensure_started(&mut self, waker: &Waker) {
        if self.thread.is_some() {
            return;
        }
        let (cmds, updates, thread) = service::spawn(waker.clone());
        (self.cmds, self.updates, self.thread) = (Some(cmds), Some(updates), thread);
    }

    pub fn poll(&mut self) -> bool {
        let items: Vec<_> = self
            .updates
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        let mut stop_requested = false;
        for update in items {
            match update {
                CuUpdate::Windows(list) => self.apply_windows(list),
                CuUpdate::Frame { window_id, bytes } => {
                    if let Some(bmp) = decode_bitmap(&bytes) {
                        self.frames.insert(window_id, bmp);
                    }
                }
                CuUpdate::Icon { window_id, png } => {
                    if let Some(bmp) = decode_bitmap(&png) {
                        self.icons.insert(window_id, bmp);
                    }
                }
                CuUpdate::StopRequested => stop_requested = true,
            }
        }
        stop_requested
    }

    fn apply_windows(&mut self, list: Vec<ControlledWindow>) {
        let had = !self.windows.is_empty();
        let keep: HashSet<u32> = list.iter().map(|w| w.window_id).collect();
        self.frames.retain(|id, _| keep.contains(id));
        self.icons.retain(|id, _| keep.contains(id));
        if !had && !list.is_empty() {
            self.preview_open = true;
        }
        if list.len() <= 1 {
            self.expanded = false;
        }
        if self.focused_id.is_some_and(|id| !keep.contains(&id)) {
            self.focused_id = None;
        }
        self.windows = list;
    }

    pub fn focus_window(&self, wid: u32) {
        if let Some(tx) = &self.cmds {
            let _ = tx.send(CuCmd::Focus(wid));
        }
    }

    pub fn unwatch_window(&mut self, wid: u32) {
        if let Some(tx) = &self.cmds {
            let _ = tx.send(CuCmd::Unwatch(wid));
        }
    }

    pub fn overlay(&mut self, ui: &mut Ui<'_>) {
        preview::render(self, ui);
    }
}

pub(crate) fn decode_bitmap(bytes: &[u8]) -> Option<Bitmap> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Bitmap::from_png(bytes).ok()
    } else if bytes.starts_with(&[0xff, 0xd8]) {
        Bitmap::from_jpeg(bytes).ok()
    } else {
        Bitmap::from_png(bytes)
            .or_else(|_| Bitmap::from_jpeg(bytes))
            .ok()
    }
}

impl Drop for ComputerUse {
    fn drop(&mut self) {
        if let Some(tx) = self.cmds.take() {
            let _ = tx.send(CuCmd::Shutdown);
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}
