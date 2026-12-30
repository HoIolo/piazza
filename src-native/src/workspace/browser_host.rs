use std::{path::Path, sync::mpsc};

use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle};
use wry::{NewWindowResponse, PageLoadEvent, RGBA, WebContext, WebView, WebViewBuilder};

use super::browser_address::is_web;

pub enum Navigation {
    Current(String),
    Popup(String),
    PageLoadFinished,
}

pub fn attach_webview(
    context: &mut Option<WebContext>,
    parent: &Parent,
    dir: &Path,
    wake: cpui::Waker,
    url: &str,
    bounds: wry::Rect,
    background: RGBA,
) -> Result<(WebView, mpsc::Receiver<Navigation>), String> {
    attach_webview_opts(context, parent, dir, wake, url, bounds, background, false)
}

pub fn attach_media_webview(
    context: &mut Option<WebContext>,
    parent: &Parent,
    dir: &Path,
    wake: cpui::Waker,
    url: &str,
    bounds: wry::Rect,
    background: RGBA,
) -> Result<(WebView, mpsc::Receiver<Navigation>), String> {
    attach_webview_opts(context, parent, dir, wake, url, bounds, background, true)
}

#[allow(clippy::too_many_arguments)]
fn attach_webview_opts(
    context: &mut Option<WebContext>,
    parent: &Parent,
    dir: &Path,
    wake: cpui::Waker,
    url: &str,
    bounds: wry::Rect,
    background: RGBA,
    autoplay: bool,
) -> Result<(WebView, mpsc::Receiver<Navigation>), String> {
    std::fs::create_dir_all(dir).map_err(err)?;
    let (sender, receiver) = mpsc::channel();
    let popup = sender.clone();
    let popup_wake = wake.clone();
    let load_sender = sender.clone();
    let load_wake = wake.clone();
    let context = context.get_or_insert_with(|| WebContext::new(Some(dir.to_path_buf())));
    let view = WebViewBuilder::new_with_web_context(context)
        .with_bounds(bounds)
        .with_url(url)
        .with_visible(false)
        .with_autoplay(autoplay)
        .with_background_color(background)
        .with_on_page_load_handler(move |event, loaded_url| {
            if matches!(event, PageLoadEvent::Finished) && loaded_url != "about:blank" {
                let _ = load_sender.send(Navigation::PageLoadFinished);
                load_wake.wake();
            }
        })
        .with_navigation_handler(move |url| {
            if url == "about:blank" {
                return true;
            }
            if !is_web(&url) {
                return false;
            }
            let _ = sender.send(Navigation::Current(url));
            wake.wake();
            true
        })
        .with_new_window_req_handler(move |url, _| {
            if is_web(&url) {
                let _ = popup.send(Navigation::Popup(url));
                popup_wake.wake();
            }
            NewWindowResponse::Deny
        })
        .build_as_child(parent)
        .map_err(err)?;
    Ok((view, receiver))
}

pub fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub struct Parent {
    handle: RawWindowHandle,
    #[cfg(target_os = "macos")]
    _view: objc2::rc::Retained<objc2_app_kit::NSView>,
}

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // The platform window remains alive for this main-thread creation call.
        Ok(unsafe { WindowHandle::borrow_raw(self.handle) })
    }
}

#[cfg(windows)]
pub fn win32_parent(window: windows_sys::Win32::Foundation::HWND) -> Result<Parent, String> {
    use raw_window_handle::Win32WindowHandle;
    use std::num::NonZeroIsize;
    let hwnd = NonZeroIsize::new(window as isize).ok_or("无法取得 Piazza 窗口")?;
    Ok(Parent {
        handle: RawWindowHandle::Win32(Win32WindowHandle::new(hwnd)),
    })
}

#[cfg(windows)]
pub fn active_parent() -> Result<Parent, String> {
    use std::process;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GA_ROOT, GetAncestor, GetForegroundWindow, GetWindowThreadProcessId,
    };

    for window in [unsafe { GetActiveWindow() }, unsafe {
        GetForegroundWindow()
    }] {
        if window.is_null() {
            continue;
        }
        let root = unsafe { GetAncestor(window, GA_ROOT) };
        let mut owner = 0;
        unsafe {
            GetWindowThreadProcessId(root, &mut owner);
        }
        if owner != process::id() {
            continue;
        }
        return win32_parent(root);
    }
    Err("请先激活 Piazza 窗口，再打开浏览器。".into())
}

#[cfg(target_os = "macos")]
pub fn active_parent() -> Result<Parent, String> {
    use objc2::{MainThreadMarker, rc::Retained};
    use objc2_app_kit::NSApplication;
    use raw_window_handle::AppKitWindowHandle;
    use std::ptr::NonNull;

    let main = MainThreadMarker::new().ok_or("浏览器须在主线程创建")?;
    let app = NSApplication::sharedApplication(main);
    let window = app
        .keyWindow()
        .or_else(|| app.mainWindow())
        .ok_or("无法取得 Piazza 窗口")?;
    let view = window.contentView().ok_or("Piazza 窗口缺少内容区域")?;
    let handle =
        NonNull::new(Retained::as_ptr(&view).cast_mut().cast()).ok_or("窗口内容区域无效")?;
    Ok(Parent {
        handle: RawWindowHandle::AppKit(AppKitWindowHandle::new(handle)),
        _view: view,
    })
}
