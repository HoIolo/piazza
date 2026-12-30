#[cfg(any(windows, target_os = "macos"))]
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

#[cfg(not(any(windows, target_os = "macos")))]
use std::path::Path;

use cpui::{IconName, Ui};

#[cfg(any(windows, target_os = "macos"))]
use cpui::Color;
#[cfg(any(windows, target_os = "macos"))]
use wry::{
    RGBA, WebContext, WebView,
    dpi::{LogicalPosition, LogicalSize},
};

#[cfg(any(windows, target_os = "macos"))]
use super::browser_host::{self, Navigation, err};
use crate::skin;
#[cfg(any(windows, target_os = "macos"))]
use crate::{browser_preview::PreviewServer, data_dir};

#[cfg(any(windows, target_os = "macos"))]
const INITIAL_REVEAL_FALLBACK: Duration = Duration::from_millis(600);
#[cfg(any(windows, target_os = "macos"))]
const PAUSE_JS: &str = "if(window.__piazzaPause){window.__piazzaPause();}else{document.querySelectorAll('video,audio').forEach(m=>{m.autoplay=false;m.pause();});}";
#[cfg(any(windows, target_os = "macos"))]
const STOP_JS: &str = "if(window.__piazzaStop){window.__piazzaStop();}else{document.querySelectorAll('video,audio').forEach(m=>{m.autoplay=false;m.pause();m.removeAttribute('src');m.load();});}";

#[cfg(any(windows, target_os = "macos"))]
fn color_to_rgba(c: Color) -> RGBA {
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    (ch(c.r), ch(c.g), ch(c.b), 255)
}

#[derive(Default)]
pub struct MediaPlayer {
    #[cfg(any(windows, target_os = "macos"))]
    server: Option<(PreviewServer, tokio::runtime::Runtime)>,
    #[cfg(any(windows, target_os = "macos"))]
    view: Option<WebView>,
    #[cfg(any(windows, target_os = "macos"))]
    context: Option<WebContext>,
    #[cfg(any(windows, target_os = "macos"))]
    navigation: Option<mpsc::Receiver<Navigation>>,
    #[cfg(any(windows, target_os = "macos"))]
    loaded: Option<(PathBuf, bool)>,
    #[cfg(any(windows, target_os = "macos"))]
    revision: u64,
    #[cfg(any(windows, target_os = "macos"))]
    pending_url: Option<String>,
    #[cfg(any(windows, target_os = "macos"))]
    rect: Option<wry::Rect>,
    #[cfg(any(windows, target_os = "macos"))]
    stable_rect: Option<wry::Rect>,
    #[cfg(any(windows, target_os = "macos"))]
    initial_loading: Option<Instant>,
    #[cfg(any(windows, target_os = "macos"))]
    reveal_pending: bool,
    #[cfg(any(windows, target_os = "macos"))]
    visible: bool,
    #[cfg(any(windows, target_os = "macos"))]
    paused_while_hidden: bool,
    #[cfg(any(windows, target_os = "macos"))]
    error: Option<String>,
    #[cfg(test)]
    last_bounds: Option<cpui::Rect>,
}

impl Drop for MediaPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

impl MediaPlayer {
    #[cfg(test)]
    pub fn last_bounds(&self) -> Option<cpui::Rect> {
        self.last_bounds
    }

    pub fn hide(&mut self) {
        #[cfg(any(windows, target_os = "macos"))]
        {
            self.stable_rect = None;
            self.reveal_pending = false;
            if self.visible {
                if let Some(view) = &self.view {
                    let _ = view.set_visible(false);
                }
                self.visible = false;
            }
        }
    }

    /// Hides the embedded player and immediately pauses any active media playback so audio
    /// never continues playing after closing the panel or switching away from the tab.
    pub fn pause_and_hide(&mut self) {
        self.hide();
        #[cfg(any(windows, target_os = "macos"))]
        {
            if !self.paused_while_hidden {
                self.paused_while_hidden = true;
                if let Some(view) = &self.view {
                    let _ = view.evaluate_script(PAUSE_JS);
                }
            }
        }
    }

    /// Completely stops and unloads the current media stream (used when leaving preview,
    /// switching projects, or closing/dropping the Files tab).
    pub fn stop(&mut self) {
        self.hide();
        #[cfg(any(windows, target_os = "macos"))]
        {
            self.paused_while_hidden = true;
            self.loaded = None;
            self.pending_url = None;
            self.initial_loading = None;
            self.error = None;
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
                let _ = view.evaluate_script(STOP_JS);
                let _ = view.load_html("");
            }
            if let Some((server, _)) = &self.server {
                server.clear_media();
            }
        }
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    pub fn view(&mut self, ui: &mut Ui<'_>, _path: &Path, is_video: bool, _covered: bool) {
        let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
        ui.column()
            .fill()
            .rounded(layout.item_radius)
            .bg(colors.canvas.alpha(1.0))
            .border(1, colors.border_subtle)
            .center()
            .gap(layout.small)
            .children(|ui| {
                ui.icon(if is_video {
                    IconName::FileVideo
                } else {
                    IconName::FileAudio
                })
                .size(28)
                .text_color(colors.tertiary)
                .passive();
                ui.text("当前平台暂不支持内置媒体播放，请点击上方「用默认应用打开」。")
                    .text_size(12.5)
                    .text_color(colors.tertiary);
            });
    }

    #[cfg(any(windows, target_os = "macos"))]
    pub fn view(&mut self, ui: &mut Ui<'_>, path: &Path, is_video: bool, covered: bool) {
        self.poll();
        let dark = ui.theme().is_dark();
        let (layout, colors) = (skin::layout(), skin::palette(dark));
        if self.loaded.as_ref() != Some(&(path.to_path_buf(), dark)) {
            match self.prepare_url(path, dark) {
                Ok(url) => {
                    self.loaded = Some((path.to_path_buf(), dark));
                    self.pending_url = Some(url);
                    self.paused_while_hidden = false;
                    self.error = None;
                }
                Err(err) => {
                    self.loaded = Some((path.to_path_buf(), dark));
                    self.pending_url = None;
                    self.error = Some(err);
                    self.hide();
                }
            }
        }

        let viewport_bg = colors.canvas.alpha(1.0);
        let loading = self.pending_url.is_some() || self.initial_loading.is_some();
        let show_placeholder = !self.visible;
        let placeholder_alpha = ui.animate_curve(
            "media-placeholder-opacity",
            f32::from(show_placeholder),
            crate::skin_tokens::motion_factor("dur-fast"),
            crate::chat_ui::motion::ease,
        );
        let mut bounds = cpui::Rect::new(0.0, 0.0, 0.0, 0.0);
        ui.column().fill().pt(2.0).children(|ui| {
            let (_, vp) = ui
                .column()
                .fill()
                .rounded(layout.item_radius)
                .bg(viewport_bg)
                .border(1, colors.border_subtle)
                .overflow_hidden()
                .center()
                .children_with_response(|ui| {
                    if show_placeholder && placeholder_alpha > 0.01 {
                        ui.column()
                            .items_center()
                            .px(layout.gutter)
                            .gap(layout.small)
                            .opacity(placeholder_alpha)
                            .children(|ui| {
                                if let Some(err) = &self.error {
                                    ui.icon(if is_video {
                                        IconName::FileVideo
                                    } else {
                                        IconName::FileAudio
                                    })
                                    .size(26)
                                    .text_color(colors.tertiary)
                                    .passive();
                                    ui.text(err)
                                        .text_size(12.5)
                                        .text_color(colors.secondary);
                                    ui.text("可点击上方「用默认应用打开」使用系统播放器播放")
                                        .text_size(12.0)
                                        .text_color(colors.tertiary);
                                } else if loading {
                                    ui.spinner().size(18.0);
                                    ui.text(if is_video {
                                        "正在加载视频…"
                                    } else {
                                        "正在加载音频…"
                                    })
                                    .text_size(12.5)
                                    .text_color(colors.tertiary);
                                } else {
                                    ui.icon(if is_video {
                                        IconName::FileVideo
                                    } else {
                                        IconName::FileAudio
                                    })
                                    .size(26)
                                    .text_color(colors.tertiary)
                                    .passive();
                                    ui.text(if is_video {
                                        "准备播放视频"
                                    } else {
                                        "准备播放音频"
                                    })
                                    .text_size(12.5)
                                    .text_color(colors.tertiary);
                                }
                            });
                    }
                });
            bounds = vp.rect();
        });
        #[cfg(test)]
        {
            self.last_bounds = Some(bounds);
        }

        if self.error.is_some() || bounds.w < 4.0 || bounds.h < 4.0 {
            self.hide();
            return;
        }
        if covered {
            self.pause_and_hide();
            return;
        }
        if ui.popup_overlaps(bounds) {
            self.hide();
            return;
        }
        self.paused_while_hidden = false;
        let rect = wry::Rect {
            position: LogicalPosition::new((bounds.x + 1.0) as f64, (bounds.y + 1.0) as f64)
                .into(),
            size: LogicalSize::new(
                (bounds.w - 2.0).max(1.0) as f64,
                (bounds.h - 2.0).max(1.0) as f64,
            )
            .into(),
        };
        if let Err(err) = self.sync(ui, rect, color_to_rgba(viewport_bg)) {
            self.error = Some(err);
            self.hide();
        }
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn prepare_url(&mut self, path: &Path, dark: bool) -> Result<String, String> {
        if self.server.is_none() {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .map_err(|error| error.to_string())?;
            let server = runtime.block_on(PreviewServer::start())?;
            self.server = Some((server, runtime));
        }
        self.revision = self.revision.wrapping_add(1);
        self.server
            .as_ref()
            .ok_or("本地媒体服务未启动")?
            .0
            .media_player_url(path, dark, self.revision)
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn sync(&mut self, ui: &mut Ui<'_>, rect: wry::Rect, background: RGBA) -> Result<(), String> {
        if !self.visible {
            if self.stable_rect != Some(rect) {
                self.stable_rect = Some(rect);
                if self.pending_url.is_some() || self.view.is_some() {
                    ui.request_repaint();
                }
                return Ok(());
            }
        } else {
            self.stable_rect = Some(rect);
        }

        if let Some(url) = self.pending_url.take() {
            if let Some(view) = &self.view {
                view.load_url(&url).map_err(err)?;
                self.initial_loading = Some(Instant::now());
            } else {
                let parent = browser_host::active_parent()?;
                let profile = data_dir::data_root()?.join("browser");
                let (view, receiver) = browser_host::attach_media_webview(
                    &mut self.context,
                    &parent,
                    &profile,
                    ui.waker(),
                    &url,
                    rect,
                    background,
                )?;
                self.navigation = Some(receiver);
                self.view = Some(view);
                self.rect = Some(rect);
                self.initial_loading = Some(Instant::now());
            }
        }

        if let Some(view) = &self.view {
            if self.rect != Some(rect) {
                view.set_bounds(rect).map_err(err)?;
                self.rect = Some(rect);
            }
            if !self.visible {
                if let Some(started) = self.initial_loading {
                    let elapsed = started.elapsed();
                    if elapsed < INITIAL_REVEAL_FALLBACK {
                        ui.request_repaint_after(INITIAL_REVEAL_FALLBACK - elapsed);
                        return Ok(());
                    }
                    self.initial_loading = None;
                    self.reveal_pending = true;
                }
                if std::mem::take(&mut self.reveal_pending) {
                    ui.request_repaint();
                    return Ok(());
                }
                view.set_visible(true).map_err(err)?;
                self.visible = true;
            }
        }
        Ok(())
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn poll(&mut self) {
        while let Some(event) = self.navigation.as_ref().and_then(|rx| rx.try_recv().ok()) {
            if matches!(event, Navigation::PageLoadFinished) {
                if self.initial_loading.take().is_some() {
                    self.reveal_pending = true;
                }
                if self.paused_while_hidden
                    && let Some(view) = &self.view
                {
                    let _ = view.evaluate_script(PAUSE_JS);
                }
            }
        }
    }
}
