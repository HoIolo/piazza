mod dialog;
mod install;
mod worker;

use std::{
    cell::Cell,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

thread_local! {
    static MODAL_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn is_modal_active() -> bool {
    MODAL_ACTIVE.with(Cell::get)
}

use cpui::{Ui, Waker};
use serde_json::{Map, Value, json};

use crate::config;

const AUTO_CHECK_INTERVAL_MS: u64 = 12 * 60 * 60 * 1000;
const STARTUP_DELAY: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub title: String,
    pub notes: String,
    pub published_at: String,
    pub html_url: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdatePhase {
    #[default]
    Idle,
    Checking {
        silent: bool,
    },
    UpToDate {
        checked_at: u64,
    },
    Available(ReleaseInfo),
    Downloading {
        info: ReleaseInfo,
        downloaded: u64,
        total: u64,
        bytes_per_sec: u64,
    },
    Extracting {
        info: ReleaseInfo,
    },
    ReadyToInstall {
        info: ReleaseInfo,
        staged_path: PathBuf,
    },
    Error {
        info: Option<ReleaseInfo>,
        message: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidebarBadge {
    pub label: String,
    pub accent: bool,
    pub progress: Option<f32>,
}

#[derive(Clone, Debug)]
struct UpdatePrefs {
    auto_check: bool,
    last_checked_at: u64,
    skipped_version: String,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self {
            auto_check: true,
            last_checked_at: 0,
            skipped_version: String::new(),
        }
    }
}

pub struct Updater {
    pub phase: UpdatePhase,
    pub modal_open: bool,
    prefs: UpdatePrefs,
    started_at: Instant,
    startup_triggered: bool,
    rx: Option<mpsc::Receiver<worker::WorkerEvent>>,
    cancel_dl: Option<Arc<AtomicBool>>,
    pending_quit: bool,
}

impl Default for Updater {
    fn default() -> Self {
        Self::new()
    }
}

impl Updater {
    pub fn new() -> Self {
        Self {
            phase: UpdatePhase::Idle,
            modal_open: false,
            prefs: load_prefs(),
            started_at: Instant::now(),
            startup_triggered: false,
            rx: None,
            cancel_dl: None,
            pending_quit: false,
        }
    }

    pub fn current_version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    pub fn auto_check(&self) -> bool {
        self.prefs.auto_check
    }

    pub fn set_auto_check(&mut self, enabled: bool) {
        if self.prefs.auto_check == enabled {
            return;
        }
        self.prefs.auto_check = enabled;
        save_prefs(&self.prefs);
    }

    pub fn open_modal(&mut self) {
        self.modal_open = true;
    }

    pub fn dismiss_modal(&mut self) {
        if !matches!(self.phase, UpdatePhase::Extracting { .. }) {
            self.modal_open = false;
        }
    }

    pub fn maybe_auto_check(&mut self, waker: &Waker, boot_ready: bool) {
        if cfg!(test) || self.startup_triggered || !boot_ready || !self.prefs.auto_check {
            return;
        }
        if self.started_at.elapsed() < STARTUP_DELAY {
            return;
        }
        self.startup_triggered = true;
        let now = now_ms();
        if now.saturating_sub(self.prefs.last_checked_at) < AUTO_CHECK_INTERVAL_MS {
            return;
        }
        self.start_check(waker, true, false);
    }

    pub fn check_manual(&mut self, waker: &Waker, open_dialog: bool) {
        if matches!(
            self.phase,
            UpdatePhase::Downloading { .. }
                | UpdatePhase::Extracting { .. }
                | UpdatePhase::ReadyToInstall { .. }
        ) {
            self.modal_open = true;
            return;
        }
        self.start_check(waker, false, open_dialog);
    }

    fn start_check(&mut self, waker: &Waker, silent: bool, open_dialog: bool) {
        if matches!(self.phase, UpdatePhase::Checking { .. }) {
            if open_dialog {
                self.modal_open = true;
            }
            return;
        }
        let proxy = configured_proxy();
        self.phase = UpdatePhase::Checking { silent };
        if open_dialog {
            self.modal_open = true;
        }
        self.rx = Some(worker::spawn_check(waker.clone(), proxy, silent));
    }

    pub fn start_download(&mut self, waker: &Waker) {
        let info = match &self.phase {
            UpdatePhase::Available(info) => info.clone(),
            UpdatePhase::Error {
                info: Some(info), ..
            } => info.clone(),
            _ => return,
        };
        if info.asset_url.is_none() {
            let _ = open::that_detached(&info.html_url);
            return;
        }
        let proxy = configured_proxy();
        let cancel = Arc::new(AtomicBool::new(false));
        let total = info.asset_size;
        self.phase = UpdatePhase::Downloading {
            info: info.clone(),
            downloaded: 0,
            total,
            bytes_per_sec: 0,
        };
        self.modal_open = true;
        self.cancel_dl = Some(Arc::clone(&cancel));
        self.rx = Some(worker::spawn_download(waker.clone(), info, proxy, cancel));
    }

    pub fn cancel_download(&mut self) {
        if let Some(flag) = self.cancel_dl.take() {
            flag.store(true, Ordering::Relaxed);
        }
        if let UpdatePhase::Downloading { info, .. } = &self.phase {
            self.phase = UpdatePhase::Available(info.clone());
        }
        self.rx = None;
    }

    pub fn skip_current_version(&mut self) {
        if let Some(info) = self.release_info() {
            self.prefs.skipped_version = info.version.clone();
            save_prefs(&self.prefs);
        }
        self.modal_open = false;
    }

    pub fn install_and_restart(&mut self) {
        let (info, staged_path) = match &self.phase {
            UpdatePhase::ReadyToInstall { info, staged_path } => {
                (info.clone(), staged_path.clone())
            }
            _ => return,
        };
        match install::launch_install_and_quit(&staged_path) {
            Ok(true) => {
                self.pending_quit = true;
            }
            Ok(false) => {
                self.modal_open = false;
            }
            Err(message) => {
                self.phase = UpdatePhase::Error {
                    info: Some(info),
                    message,
                };
            }
        }
    }

    pub fn poll(&mut self, ui: &mut Ui<'_>) {
        if std::mem::take(&mut self.pending_quit) {
            ui.quit();
            return;
        }
        let mut drained = Vec::new();
        let mut closed = false;
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(ev) => drained.push(ev),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        closed = true;
                        break;
                    }
                }
            }
        }
        if closed {
            self.rx = None;
            self.cancel_dl = None;
        }
        for ev in drained {
            self.apply_event(ev);
        }
    }

    fn apply_event(&mut self, ev: worker::WorkerEvent) {
        match ev {
            worker::WorkerEvent::CheckDone { silent, result } => {
                self.rx = None;
                let now = now_ms();
                match result {
                    Ok(Some(info)) => {
                        self.prefs.last_checked_at = now;
                        save_prefs(&self.prefs);
                        let skipped = silent && self.prefs.skipped_version == info.version;
                        self.phase = UpdatePhase::Available(info);
                        if !skipped {
                            self.modal_open = true;
                        }
                    }
                    Ok(None) => {
                        self.prefs.last_checked_at = now;
                        save_prefs(&self.prefs);
                        self.phase = UpdatePhase::UpToDate { checked_at: now };
                    }
                    Err(message) => {
                        if silent {
                            self.phase = UpdatePhase::Idle;
                        } else {
                            self.phase = UpdatePhase::Error {
                                info: None,
                                message,
                            };
                        }
                    }
                }
            }
            worker::WorkerEvent::DownloadProgress {
                downloaded,
                total,
                bytes_per_sec,
            } => {
                if let UpdatePhase::Downloading {
                    downloaded: d,
                    total: t,
                    bytes_per_sec: bps,
                    ..
                } = &mut self.phase
                {
                    *d = downloaded;
                    if total > 0 {
                        *t = total;
                    }
                    *bps = bytes_per_sec;
                }
            }
            worker::WorkerEvent::DownloadExtracting => {
                if let UpdatePhase::Downloading { info, .. } = &self.phase {
                    self.phase = UpdatePhase::Extracting { info: info.clone() };
                }
            }
            worker::WorkerEvent::DownloadReady { staged_path } => {
                self.rx = None;
                self.cancel_dl = None;
                let info = match &self.phase {
                    UpdatePhase::Downloading { info, .. }
                    | UpdatePhase::Extracting { info } => Some(info.clone()),
                    _ => None,
                };
                if let Some(info) = info {
                    self.phase = UpdatePhase::ReadyToInstall { info, staged_path };
                    self.modal_open = true;
                }
            }
            worker::WorkerEvent::DownloadError { message } => {
                self.rx = None;
                self.cancel_dl = None;
                let info = self.release_info().cloned();
                self.phase = UpdatePhase::Error { info, message };
                self.modal_open = true;
            }
            worker::WorkerEvent::DownloadCancelled => {
                self.rx = None;
                self.cancel_dl = None;
                if let UpdatePhase::Downloading { info, .. } = &self.phase {
                    self.phase = UpdatePhase::Available(info.clone());
                }
            }
        }
    }

    pub fn release_info(&self) -> Option<&ReleaseInfo> {
        match &self.phase {
            UpdatePhase::Available(info)
            | UpdatePhase::Downloading { info, .. }
            | UpdatePhase::Extracting { info }
            | UpdatePhase::ReadyToInstall { info, .. } => Some(info),
            UpdatePhase::Error { info, .. } => info.as_ref(),
            _ => None,
        }
    }

    pub fn sidebar_badge(&self) -> Option<SidebarBadge> {
        if self.modal_open {
            return None;
        }
        match &self.phase {
            UpdatePhase::Available(info) => Some(SidebarBadge {
                label: format!("发现新版本 v{}", info.version),
                accent: true,
                progress: None,
            }),
            UpdatePhase::Downloading {
                downloaded, total, ..
            } => {
                let ratio = if *total > 0 {
                    (*downloaded as f32 / *total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let pct = (ratio * 100.0).round() as u32;
                Some(SidebarBadge {
                    label: format!("正在下载更新 {pct}%"),
                    accent: true,
                    progress: Some(ratio),
                })
            }
            UpdatePhase::Extracting { .. } => Some(SidebarBadge {
                label: "正在准备更新包…".into(),
                accent: true,
                progress: Some(0.95),
            }),
            UpdatePhase::ReadyToInstall { info, .. } => Some(SidebarBadge {
                label: format!("v{} 已就绪 · 重启更新", info.version),
                accent: true,
                progress: Some(1.0),
            }),
            _ => None,
        }
    }

    pub fn about_status_text(&self) -> String {
        match &self.phase {
            UpdatePhase::Idle => "Piazza · CPUI + Pi Runtime".into(),
            UpdatePhase::Checking { .. } => "正在检查 GitHub 最新版本…".into(),
            UpdatePhase::UpToDate { .. } => "当前已是最新版本".into(),
            UpdatePhase::Available(info) => format!("发现新版本 v{}，点击即可更新", info.version),
            UpdatePhase::Downloading {
                downloaded, total, ..
            } => {
                let pct = if *total > 0 {
                    ((*downloaded as f64 / *total as f64) * 100.0).round() as u32
                } else {
                    0
                };
                format!("正在下载更新（{pct}%）…")
            }
            UpdatePhase::Extracting { .. } => "正在解压安装包…".into(),
            UpdatePhase::ReadyToInstall { info, .. } => {
                format!("v{} 已下载就绪，重启后完成安装", info.version)
            }
            UpdatePhase::Error { message, .. } => message.clone(),
        }
    }

    pub fn render_modal(&mut self, ui: &mut Ui<'_>) {
        MODAL_ACTIVE.with(|c| c.set(self.modal_open));
        dialog::render(self, ui);
        MODAL_ACTIVE.with(|c| c.set(self.modal_open));
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn configured_proxy() -> String {
    config::settings_path()
        .ok()
        .and_then(|p| config::read_json(&p).ok())
        .and_then(|v| {
            v["httpProxy"]
                .as_str()
                .or_else(|| v["proxy"].as_str())
                .map(|s| s.trim().to_owned())
        })
        .unwrap_or_default()
}

fn load_prefs() -> UpdatePrefs {
    let Some(val) = config::settings_path()
        .ok()
        .and_then(|p| config::read_json(&p).ok())
    else {
        return UpdatePrefs::default();
    };
    let obj = &val["updater"];
    UpdatePrefs {
        auto_check: obj["autoCheck"].as_bool().unwrap_or(true),
        last_checked_at: obj["lastCheckedAt"].as_u64().unwrap_or(0),
        skipped_version: obj["skippedVersion"].as_str().unwrap_or("").to_owned(),
    }
}

fn save_prefs(prefs: &UpdatePrefs) {
    let Ok(path) = config::settings_path() else {
        return;
    };
    let orig = config::read_json(&path).unwrap_or_else(|_| Value::Object(Map::new()));
    let patch = json!({
        "updater": {
            "autoCheck": prefs.auto_check,
            "lastCheckedAt": prefs.last_checked_at,
            "skippedVersion": prefs.skipped_version,
        }
    });
    let merged = config::merge_top_level(&orig, &patch);
    let _ = config::write_json(&path, &merged);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_release() -> ReleaseInfo {
        ReleaseInfo {
            version: "0.6.0".into(),
            tag: "v0.6.0".into(),
            title: "Piazza v0.6.0".into(),
            notes: "### 本次更新亮点\n- **全新毛玻璃视觉**：原生支持 Windows Acrylic / Mica 与 macOS 材质\n- **Token 实时速率与上下文进度仪**：生成中实时测速、回复底部明细与整场会话平均速度\n- **小熊猫自动更新体验**：内置版本检测、后台断点下载与一键重启更新".into(),
            published_at: "2026-12-27T00:00:00Z".into(),
            html_url: "https://github.com/HoIolo/piazza/releases/tag/v0.6.0".into(),
            asset_name: Some("Piazza_0.6.0_x64-windows.zip".into()),
            asset_url: Some("https://example.invalid/Piazza_0.6.0_x64-windows.zip".into()),
            asset_size: 92_400_000,
        }
    }

    #[test]
    fn sidebar_badge_tracks_background_download_and_hides_when_modal_open() {
        let mut updater = Updater {
            phase: UpdatePhase::Downloading {
                info: sample_release(),
                downloaded: 46_200_000,
                total: 92_400_000,
                bytes_per_sec: 8_400_000,
            },
            modal_open: false,
            ..Updater::default()
        };
        let badge = updater.sidebar_badge().expect("background badge");
        assert!(badge.label.contains("50%"));
        assert!((badge.progress.unwrap() - 0.5).abs() < 0.01);

        updater.open_modal();
        assert!(updater.sidebar_badge().is_none());
    }

    #[test]
    fn skipped_version_suppresses_silent_popup_but_manual_check_opens() {
        let mut updater = Updater::default();
        updater.prefs.skipped_version = "0.6.0".into();
        updater.apply_event(worker::WorkerEvent::CheckDone {
            silent: true,
            result: Ok(Some(sample_release())),
        });
        assert!(!updater.modal_open);
        assert!(matches!(updater.phase, UpdatePhase::Available(_)));

        updater.apply_event(worker::WorkerEvent::CheckDone {
            silent: false,
            result: Ok(Some(sample_release())),
        });
        assert!(updater.modal_open);
    }

    #[test]
    fn update_modal_renders_cleanly_offscreen_across_phases() {
        for phase in [
            UpdatePhase::Available(sample_release()),
            UpdatePhase::Downloading {
                info: sample_release(),
                downloaded: 58_900_000,
                total: 92_400_000,
                bytes_per_sec: 7_850_000,
            },
            UpdatePhase::ReadyToInstall {
                info: sample_release(),
                staged_path: PathBuf::from("staged"),
            },
            UpdatePhase::UpToDate { checked_at: 1 },
        ] {
            let mut app = crate::visual::Preview(crate::visual_fixture::fixture(true));
            app.0.updater.phase = phase;
            app.0.updater.modal_open = true;
            let mut ctx = cpui::Context::new(cpui::Theme {
                motion: 0.0,
                ..crate::skin::theme(false)
            });
            ctx.set_locale(cpui::Locale::zh_cn());
            let mut target = cpui::Offscreen::new(1100.0, 760.0, 1.0).unwrap();
            for _ in 0..3 {
                let out = ctx.frame(&mut target, &mut app);
                assert!(out.drawn);
            }
        }
    }

    #[test]
    #[ignore = "captures mascot update modal previews into PIAZZA_UPDATER_PREVIEW"]
    fn capture_update_modal_previews() {
        let dir = std::path::PathBuf::from(
            std::env::var("PIAZZA_UPDATER_PREVIEW").expect("PIAZZA_UPDATER_PREVIEW"),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let save_png = |path: std::path::PathBuf, target: &cpui::Offscreen| {
            let f = target.snapshot();
            let mut file = std::fs::File::create(path).unwrap();
            let mut enc = png::Encoder::new(&mut file, f.width, f.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let mut rgba = Vec::with_capacity(f.pixels.len() * 4);
            for p in &f.pixels {
                rgba.extend_from_slice(&[
                    ((p >> 16) & 0xff) as u8,
                    ((p >> 8) & 0xff) as u8,
                    (p & 0xff) as u8,
                    ((p >> 24) & 0xff) as u8,
                ]);
            }
            w.write_image_data(&rgba).unwrap();
        };

        let cases = [
            ("available-light", false, UpdatePhase::Available(sample_release())),
            ("available-dark", true, UpdatePhase::Available(sample_release())),
            (
                "downloading-light",
                false,
                UpdatePhase::Downloading {
                    info: sample_release(),
                    downloaded: 58_900_000,
                    total: 92_400_000,
                    bytes_per_sec: 7_850_000,
                },
            ),
            (
                "downloading-dark",
                true,
                UpdatePhase::Downloading {
                    info: sample_release(),
                    downloaded: 58_900_000,
                    total: 92_400_000,
                    bytes_per_sec: 7_850_000,
                },
            ),
            (
                "ready-light",
                false,
                UpdatePhase::ReadyToInstall {
                    info: sample_release(),
                    staged_path: PathBuf::from("staged"),
                },
            ),
            ("uptodate-dark", true, UpdatePhase::UpToDate { checked_at: 1 }),
        ];

        for (tag, dark, phase) in cases {
            let mut app = crate::visual::Preview(crate::visual_fixture::fixture(true));
            app.0.updater.phase = phase;
            app.0.updater.modal_open = true;
            let mut ctx = cpui::Context::new(cpui::Theme {
                motion: 0.0,
                ..crate::skin::theme(dark)
            });
            ctx.set_locale(cpui::Locale::zh_cn());
            let mut target = cpui::Offscreen::new(1100.0, 760.0, 2.0).unwrap();
            for _ in 0..4 {
                ctx.frame(&mut target, &mut app);
            }
            save_png(dir.join(format!("update-{tag}.png")), &target);
        }

        // Also capture sidebar background download pill with modal closed!
        let mut app = crate::visual::Preview(crate::visual_fixture::fixture(true));
        app.0.updater.phase = UpdatePhase::Downloading {
            info: sample_release(),
            downloaded: 58_900_000,
            total: 92_400_000,
            bytes_per_sec: 7_850_000,
        };
        app.0.updater.modal_open = false;
        let mut ctx = cpui::Context::new(cpui::Theme {
            motion: 0.0,
            ..crate::skin::theme(false)
        });
        ctx.set_locale(cpui::Locale::zh_cn());
        let mut target = cpui::Offscreen::new(1100.0, 760.0, 2.0).unwrap();
        for _ in 0..4 {
            ctx.frame(&mut target, &mut app);
        }
        save_png(dir.join("update-sidebar-pill.png"), &target);
    }
}
