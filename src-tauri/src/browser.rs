//! 内嵌浏览器面板。
//!
//! 为什么不是 `<iframe>`：绝大多数站点都发 `Content-Security-Policy: frame-ancestors`
//! 或 `X-Frame-Options`，明确禁止被别的来源嵌入，iframe 里永远是空白。
//! 这里改用 Tauri 的子 webview——真正的原生 WKWebView / WebView2，不受这些响应头约束。
//!
//! 为什么本地 `.html` 走本机回环 HTTP 而不是 `data:` URL：
//! 1. Tauri 2 默认禁用了 `data:` URL（未开启 `webview-data-url` feature 时 `add_child` 会直接报错）；
//! 2. `data:` URL 体积受限且无法解析同目录下的相对 CSS / JS / 图片资源。
//! 用只监听 `127.0.0.1:0` + 随机 token 的轻量只读预览服务，既跨平台又支持相对资源与刷新。

use std::sync::atomic::{AtomicU64, Ordering};

use tauri::{
    webview::WebviewBuilder, window::Window, LogicalPosition, LogicalSize, Rect, Url, Webview,
    WebviewUrl,
};
use tokio::sync::Mutex;

use crate::browser_preview::PreviewServer;

/// 子 webview 的固定标签：整个应用只用一个，切页面靠导航复用
const LABEL: &str = "panel-browser";

/// 标准桌面浏览器 UA。
///
/// macOS WKWebView 默认 UA 不含 `Version/... Safari/...`，百度等站点会把它当成不支持
/// HTTPS 的老旧客户端，返回 `location.replace("http://...")`，又被 WebKit HSTS 升回
/// `https://`，形成每秒十几次的死循环重载与白屏。补齐标准 UA 后各大站点均正常渲染。
#[cfg(target_os = "macos")]
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
#[cfg(target_os = "windows")]
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Default)]
struct InnerState {
    /// 当前已导航键（含 revision，回车或刷新同一地址时也能重新导航）
    current_key: Option<String>,
    /// 本机 HTML 静态预览服务（按需启动，随进程退出）
    preview: Option<PreviewServer>,
}

pub struct BrowserState {
    inner: Mutex<InnerState>,
    /// 每次 hide 递增，阻止慢一步返回的 show 把视图重新盖到浮层/其他标签上
    visibility_gen: AtomicU64,
}

impl Default for BrowserState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(InnerState::default()),
            visibility_gen: AtomicU64::new(0),
        }
    }
}

/// 矩形以逻辑像素给出，原点在窗口内容区左上角
#[derive(serde::Deserialize, Clone, Copy)]
pub struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn existing(window: &Window, label: &str) -> Option<Webview> {
    window.webviews().into_iter().find(|w| w.label() == label)
}

fn apply_bounds(view: &Webview, bounds: &Bounds) -> Result<(), String> {
    view.set_bounds(Rect {
        position: LogicalPosition::new(bounds.x, bounds.y).into(),
        size: LogicalSize::new(bounds.width.max(1.0), bounds.height.max(1.0)).into(),
    })
    .map_err(|e| e.to_string())
}

/// 创建或复用子 webview，并把它摆到给定矩形。
///
/// 必须是 `async fn`：Windows 上 WebView2 的 `add_child` 若在同步 command（UI 线程）里调用会死锁；
/// 同时通过 `BrowserState::inner` 互斥锁串行化创建，避免首帧 `rAF` 与 `ResizeObserver` 竞态重复创建。
#[tauri::command]
pub async fn browser_show(
    window: Window,
    state: tauri::State<'_, BrowserState>,
    url: Option<String>,
    html_path: Option<String>,
    revision: Option<u64>,
    bounds: Bounds,
) -> Result<(), String> {
    if bounds.width < 1.0 || bounds.height < 1.0 {
        return browser_hide(window, state).await;
    }

    let my_gen = state.visibility_gen.load(Ordering::SeqCst);
    let mut inner = state.inner.lock().await;
    if state.visibility_gen.load(Ordering::SeqCst) != my_gen {
        return Ok(());
    }

    let rev = revision.unwrap_or(0);
    let (parsed, nav_key) = if let Some(path) = html_path.filter(|p| !p.trim().is_empty()) {
        if inner.preview.is_none() {
            inner.preview = Some(PreviewServer::start().await?);
        }
        let local_url = inner.preview.as_ref().ok_or("本地预览服务不可用")?.local_url(&path, rev)?;
        let parsed = Url::parse(&local_url).map_err(|e| format!("本地预览地址无效：{e}"))?;
        let key = format!("html:{path}#{rev}");
        (parsed, key)
    } else if let Some(raw_url) = url.filter(|u| !u.trim().is_empty()) {
        let parsed = Url::parse(raw_url.trim()).map_err(|e| format!("地址无效：{e}"))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err("仅支持 HTTP / HTTPS 网址或本地 .html 文件".into());
        }
        let key = format!("url:{raw_url}#{rev}");
        (parsed, key)
    } else {
        return Err("缺少目标网址或本地 HTML 路径".into());
    };

    let (view, just_created) = match existing(&window, LABEL) {
        Some(view) => (view, false),
        None => {
            let win_for_new_tab = window.clone();
            #[allow(unused_mut)]
            let mut builder = WebviewBuilder::new(LABEL, WebviewUrl::External(parsed.clone()))
                .user_agent(BROWSER_USER_AGENT)
                .on_new_window(move |url, _features| {
                    // 百度搜索结果等 target="_blank" 链接在当前内嵌浏览器中打开，避免点击无反应
                    if matches!(url.scheme(), "http" | "https") {
                        if let Some(view) = existing(&win_for_new_tab, LABEL) {
                            let _ = view.navigate(url);
                        }
                    }
                    tauri::webview::NewWindowResponse::Deny
                });
            // macOS 上 wry 0.57 若设置 background_color 会把 WKWebView 的 drawsBackground 关掉，
            // 反而让无底色页面变透明；保持默认不透明白底，非 macOS 再显式填白底。
            #[cfg(not(target_os = "macos"))]
            {
                builder = builder.background_color(tauri::webview::Color(255, 255, 255, 255));
            }
            let view = window
                .add_child(
                    builder,
                    LogicalPosition::new(bounds.x, bounds.y),
                    LogicalSize::new(bounds.width.max(1.0), bounds.height.max(1.0)),
                )
                .map_err(|e| format!("创建内置浏览器视图失败：{e}"))?;
            (view, true)
        }
    };

    if state.visibility_gen.load(Ordering::SeqCst) != my_gen {
        let _ = view.hide();
        return Ok(());
    }

    if just_created {
        inner.current_key = Some(nav_key);
    } else if inner.current_key.as_deref() != Some(nav_key.as_str()) {
        view.navigate(parsed).map_err(|e| format!("页面跳转失败：{e}"))?;
        inner.current_key = Some(nav_key);
    }

    apply_bounds(&view, &bounds)?;
    view.show().map_err(|e| format!("显示内置浏览器失败：{e}"))
}

/// 只挪位置：面板拖宽、窗口缩放、侧栏展开/收起都走这里
#[tauri::command]
pub async fn browser_bounds(
    window: Window,
    state: tauri::State<'_, BrowserState>,
    bounds: Bounds,
) -> Result<(), String> {
    let _guard = state.inner.lock().await;
    if bounds.width < 1.0 || bounds.height < 1.0 {
        if let Some(view) = existing(&window, LABEL) {
            let _ = view.hide();
        }
        return Ok(());
    }
    match existing(&window, LABEL) {
        Some(view) => apply_bounds(&view, &bounds),
        None => Ok(()),
    }
}

/// 切到别的标签、打开查看器、面板收起时都要藏起来，
/// 否则这个原生视图会一直盖在 React 画的界面上面
#[tauri::command]
pub async fn browser_hide(
    window: Window,
    state: tauri::State<'_, BrowserState>,
) -> Result<(), String> {
    state.visibility_gen.fetch_add(1, Ordering::SeqCst);
    let _guard = state.inner.lock().await;
    if let Some(view) = existing(&window, LABEL) {
        view.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn browser_reload(
    window: Window,
    state: tauri::State<'_, BrowserState>,
) -> Result<(), String> {
    let _guard = state.inner.lock().await;
    match existing(&window, LABEL) {
        Some(view) => view.reload().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}
