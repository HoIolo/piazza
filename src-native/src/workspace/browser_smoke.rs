use std::{
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, GW_CHILD, GetWindow, MSG, PM_REMOVE,
            PeekMessageW, TranslateMessage, WS_OVERLAPPED,
        },
    },
    w,
};
use wry::dpi::{LogicalPosition, LogicalSize};

use super::{Browser, browser_host};

struct TestWindow(HWND);

impl Drop for TestWindow {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

#[test]
#[ignore = "requires the Windows WebView2 runtime"]
fn loads_local_html_in_a_child_window() {
    let window = TestWindow(unsafe {
        CreateWindowExW(
            0,
            w!("STATIC"),
            w!("Piazza WebView2 test"),
            WS_OVERLAPPED,
            0,
            0,
            640,
            480,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        )
    });
    assert!(!window.0.is_null());
    let parent = browser_host::win32_parent(window.0).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let mut browser = Browser::default();
    std::fs::write(
        temp.path().join("preview.html"),
        "<script>location.replace('loaded.html')</script>",
    )
    .unwrap();
    std::fs::write(
        temp.path().join("loaded.html"),
        "<title>Piazza loaded</title>",
    )
    .unwrap();
    let resolved = browser
        .address
        .resolve(temp.path().to_str().unwrap(), "preview.html")
        .unwrap();
    assert!(resolved.display_url.starts_with("file:///"));
    let rect = wry::Rect {
        position: LogicalPosition::new(25.0, 40.0).into(),
        size: LogicalSize::new(320.0, 270.0).into(),
    };
    browser
        .attach(
            &parent,
            &temp.path().join("profile"),
            cpui::Waker::new(|| {}),
            &resolved.webview_url,
            rect,
            (255, 255, 255, 255),
        )
        .unwrap();
    browser.initial_loading = Some(Instant::now());
    assert!(!unsafe { GetWindow(window.0, GW_CHILD) }.is_null());
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        browser.poll();
        let view = browser.view.as_ref().unwrap();
        if view.url().is_ok_and(|url| url.ends_with("/loaded.html"))
            && browser.initial_loading.is_none()
        {
            break;
        }
        assert!(Instant::now() < deadline, "本地页面脚本未触发导航或未收到加载完成事件");
        std::thread::sleep(Duration::from_millis(10));
    }
    browser.view.as_ref().unwrap().set_visible(true).unwrap();
    browser.visible = true;
    browser.hide();
    assert!(!browser.visible);
    assert!(browser.stable_rect.is_none());
}
