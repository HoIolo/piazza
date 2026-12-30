use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

use cpui::{Color, IconName, Side, Ui};
use wry::{
    RGBA, WebContext, WebView,
    dpi::{LogicalPosition, LogicalSize},
};

use super::{
    browser_address::{self, Address},
    browser_host::{self, Navigation, err},
};
use crate::{data_dir, form_controls, skin};

/// Maximum time to keep a newly attached WebView hidden while waiting for its first
/// `PageLoadEvent::Finished`, so slow remote sites still stream progressively.
const INITIAL_REVEAL_FALLBACK: Duration = Duration::from_millis(600);

#[derive(Default)]
pub struct Browser {
    view: Option<WebView>,
    context: Option<WebContext>,
    address: Address,
    navigation: Option<mpsc::Receiver<Navigation>>,
    addr: String,
    pending: Option<String>,
    local_file: Option<String>,
    /// Canonical local HTML file currently previewed (if any), for "源码" and external open.
    active_local: Option<PathBuf>,
    error: Option<String>,
    rect: Option<wry::Rect>,
    /// Last settled viewport rect painted by CPUI while the native child window was hidden.
    /// Requiring one stable painted frame before calling `set_visible(true)` ensures CPUI
    /// has already blitted the clean themed surface underneath the hollow Win32 child HWND.
    stable_rect: Option<wry::Rect>,
    /// Timestamp when the WebView was freshly attached and is awaiting its first page load.
    initial_loading: Option<Instant>,
    /// Wait one frame after clearing the loading spinner so CPUI blits a clean solid canvas
    /// before Windows maps the hollow `WRY_WEBVIEW` child HWND on top.
    reveal_pending: bool,
    visible: bool,
}

fn color_to_rgba(c: Color) -> RGBA {
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    (ch(c.r), ch(c.g), ch(c.b), 255)
}

impl Browser {
    pub fn navigate(&mut self, address: String) {
        self.addr = address.clone();
        self.local_file = Some(address);
    }

    pub fn hide(&mut self) {
        self.stable_rect = None;
        self.reveal_pending = false;
        if self.visible {
            if let Some(view) = &self.view {
                let _ = view.set_visible(false);
            }
            self.visible = false;
        }
    }

    fn external_open_target(&self, cwd: &str) -> Option<String> {
        if let Some(path) = &self.active_local {
            return browser_address::file_url(path)
                .or_else(|| Some(path.to_string_lossy().into_owned()));
        }
        let trimmed = self.addr.trim();
        if trimmed.is_empty() {
            return None;
        }
        if browser_address::is_web(trimmed) {
            return Some(trimmed.to_owned());
        }
        if let Some(local) = browser_address::parse_local_file_input(cwd, trimmed) {
            return browser_address::file_url(&local)
                .or_else(|| Some(local.to_string_lossy().into_owned()));
        }
        None
    }

    fn source_rel_path(&self, cwd: &str) -> Option<String> {
        if let Some(path) = &self.active_local {
            return browser_address::workspace_relative(cwd, path);
        }
        browser_address::parse_local_file_input(cwd, &self.addr)
            .and_then(|path| browser_address::workspace_relative(cwd, &path))
    }

    pub fn view(&mut self, ui: &mut Ui<'_>, cwd: &str, covered: bool) -> Option<String> {
        let mut source = None;
        self.poll();
        if let Some(path) = self.local_file.take() {
            self.pending = None;
            match crate::files::workspace_path(cwd, &path) {
                Ok(file) if file.is_file() => {
                    self.active_local = Some(file.clone());
                    self.addr = browser_address::file_url(&file)
                        .unwrap_or_else(|| file.to_string_lossy().into_owned());
                    self.pending = Some(self.addr.clone());
                }
                _ => {
                    self.active_local = None;
                    self.addr = path;
                    self.error = Some("无法打开项目内的 HTML 文件".into());
                    self.hide();
                }
            }
        }
        let layout = skin::layout();
        let colors = skin::palette(ui.theme().is_dark());
        let open_target = self.external_open_target(cwd);
        let source_rel = self.source_rel_path(cwd);

        // Give the toolbar comfortable vertical padding so the 2.5px input focus ring
        // is never clipped by the top edge or the WebView viewport below.
        ui.row()
            .w_fill()
            .py(3.0)
            .px(2.0)
            .gap(6.0)
            .items_center()
            .children(|ui| {
                ui.row().items_center().gap(2.0).children(|ui| {
                    for (title, icon, script) in [
                        ("后退", IconName::ArrowLeft, "history.back()"),
                        ("前进", IconName::ArrowRight, "history.forward()"),
                        ("刷新", IconName::Refresh, "location.reload()"),
                    ] {
                        if ui
                            .button(title)
                            .icon(icon)
                            .icon_only()
                            .small()
                            .ghost()
                            .tooltip(title)
                            .tooltip_side(Side::Top)
                            .disabled(self.view.is_none())
                            .clicked()
                        {
                            if let Some(view) = &self.view {
                                let _ = view.evaluate_script(script);
                            }
                        }
                    }
                });
                ui.row().fill().items_center().children(|ui| {
                    if form_controls::text_input(ui, &mut self.addr)
                        .placeholder("输入网址或 HTML 路径")
                        .compact()
                        .show()
                        .submitted()
                    {
                        self.pending = Some(self.addr.clone());
                    }
                });
                ui.row().items_center().gap(2.0).children(|ui| {
                    if let Some(local) = &self.active_local
                        && ui
                            .button(super::file_icons::reveal_label())
                            .icon(IconName::FolderOpen)
                            .icon_only()
                            .small()
                            .ghost()
                            .tooltip(super::file_icons::reveal_label())
                            .tooltip_side(Side::Top)
                            .clicked()
                        && let Err(error) =
                            crate::external::reveal_in_file_manager(&local.to_string_lossy())
                    {
                        self.error = Some(error);
                    }
                    if let Some(target) = &open_target
                        && ui
                            .button("在默认浏览器中打开")
                            .icon(IconName::ExternalLink)
                            .icon_only()
                            .small()
                            .ghost()
                            .tooltip("在默认浏览器中打开")
                            .tooltip_side(Side::Top)
                            .clicked()
                    {
                        if let Err(error) = open::that_detached(target) {
                            self.error = Some(format!("无法在外部浏览器打开：{error}"));
                        }
                    }
                    if let Some(rel) = &source_rel
                        && ui
                            .button("源码")
                            .small()
                            .ghost()
                            .icon(IconName::FileCode)
                            .tooltip("查看 HTML 源码")
                            .tooltip_side(Side::Top)
                            .clicked()
                    {
                        source = Some(rel.clone());
                    }
                });
            });
        let danger = ui.theme().danger;
        if let Some(error) = &self.error {
            ui.text(error).text_color(danger).w_fill();
        }
        let viewport_bg = colors.canvas.alpha(1.0);
        let loading = self.pending.is_some() || self.initial_loading.is_some();
        let show_placeholder = !self.visible;
        let placeholder_alpha = ui.animate_curve(
            "browser-placeholder-opacity",
            f32::from(show_placeholder),
            crate::skin_tokens::motion_factor("dur-fast"),
            crate::chat_ui::motion::ease,
        );
        let mut bounds = cpui::Rect::new(0.0, 0.0, 0.0, 0.0);
        ui.column().fill().pt(4.0).children(|ui| {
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
                            .gap(layout.small)
                            .opacity(placeholder_alpha)
                            .children(|ui| {
                                if loading {
                                    ui.spinner().size(18.0);
                                    ui.text("正在加载页面…")
                                        .text_size(12.5)
                                        .text_color(colors.tertiary);
                                } else if self.view.is_none() {
                                    ui.icon(IconName::Globe)
                                        .size(22)
                                        .text_color(colors.tertiary)
                                        .passive();
                                    ui.text("输入网址或从对话中打开 HTML 预览")
                                        .text_size(12.5)
                                        .text_color(colors.tertiary);
                                }
                            });
                    }
                });
            bounds = vp.rect();
        });
        if covered || ui.popup_overlaps(bounds) || bounds.w < 4.0 || bounds.h < 4.0 {
            self.hide();
            return source;
        }
        let rect = wry::Rect {
            position: LogicalPosition::new((bounds.x + 1.0) as f64, (bounds.y + 1.0) as f64).into(),
            size: LogicalSize::new((bounds.w - 2.0).max(1.0) as f64, (bounds.h - 2.0).max(1.0) as f64)
                .into(),
        };
        if let Err(error) = self.sync(ui, cwd, rect, color_to_rgba(viewport_bg)) {
            self.error = Some(error);
        }
        source
    }

    fn sync(
        &mut self,
        ui: &mut Ui<'_>,
        cwd: &str,
        rect: wry::Rect,
        background: RGBA,
    ) -> Result<(), String> {
        // Gate initial attach and re-show behind one settled painted frame: `Response::rect()`
        // reports the previous frame's layout, and CPUI's BitBlt runs after `App::ui()`. Waiting
        // one frame ensures the parent surface at `rect` has already been painted with the clean
        // browser canvas before Windows maps the hollow `WRY_WEBVIEW` child HWND on top.
        if !self.visible {
            if self.stable_rect != Some(rect) {
                self.stable_rect = Some(rect);
                if self.pending.is_some() || self.view.is_some() {
                    ui.request_repaint();
                }
                return Ok(());
            }
        } else {
            self.stable_rect = Some(rect);
        }

        if let Some(raw) = self.pending.take() {
            let resolved = self.address.resolve(cwd, &raw)?;
            self.addr = resolved.display_url;
            self.active_local = resolved.local_file;
            if let Some(view) = &self.view {
                view.load_url(&resolved.webview_url).map_err(err)?;
            } else {
                let parent = browser_host::active_parent()?;
                let profile = data_dir::data_root()?.join("browser");
                self.attach(
                    &parent,
                    &profile,
                    ui.waker(),
                    &resolved.webview_url,
                    rect,
                    background,
                )?;
                self.rect = Some(rect);
                self.initial_loading = Some(Instant::now());
            }
            self.error = None;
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

    fn attach(
        &mut self,
        parent: &browser_host::Parent,
        dir: &Path,
        wake: cpui::Waker,
        url: &str,
        bounds: wry::Rect,
        background: RGBA,
    ) -> Result<(), String> {
        let (view, receiver) = browser_host::attach_webview(
            &mut self.context,
            parent,
            dir,
            wake,
            url,
            bounds,
            background,
        )?;
        self.navigation = Some(receiver);
        self.view = Some(view);
        Ok(())
    }

    fn poll(&mut self) {
        while let Some(event) = self.navigation.as_ref().and_then(|rx| rx.try_recv().ok()) {
            match event {
                Navigation::Current(url) if self.address.preview_url() != Some(&url) => {
                    self.active_local = None;
                    self.addr = url;
                }
                Navigation::Current(_) => {}
                Navigation::Popup(url) => self.pending = Some(url),
                Navigation::PageLoadFinished => {
                    if self.initial_loading.take().is_some() {
                        self.reveal_pending = true;
                    }
                }
            }
        }
    }
}

#[cfg(all(test, windows))]
#[path = "browser_smoke.rs"]
mod smoke;
