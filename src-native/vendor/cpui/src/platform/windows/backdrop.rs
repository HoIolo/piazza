//! Windows 11 DWM system backdrops (`Acrylic` and `Mica Alt`) with automatic fallback on
//! Windows 10, disabled DWM composition, or disabled system transparency effects.

use std::mem::size_of;
use std::ptr;

use windows_sys::Win32::Foundation::{BOOL, HWND};
use windows_sys::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMSBT_TABBEDWINDOW,
    DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DwmExtendFrameIntoClientArea,
    DwmIsCompositionEnabled, DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WS_SYSMENU,
};
use winit::platform::windows::WindowExtWindows;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use super::appearance;
use crate::Backdrop;

const SHEET_OF_GLASS: MARGINS = MARGINS {
    cxLeftWidth: -1,
    cxRightWidth: -1,
    cyTopHeight: -1,
    cyBottomHeight: -1,
};

const NO_MARGINS: MARGINS = MARGINS {
    cxLeftWidth: 0,
    cxRightWidth: 0,
    cyTopHeight: 0,
    cyBottomHeight: 0,
};

/// Applies `backdrop` to `window` and returns whether a translucent DWM backdrop is active.
pub(crate) fn apply(window: &Window, backdrop: Backdrop) -> bool {
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return false;
    };
    let hwnd = handle.hwnd.get() as HWND;

    let mut composed: BOOL = 0;
    // SAFETY: `composed` is a writable `BOOL` local.
    let dwm_ok = unsafe { DwmIsCompositionEnabled(&mut composed) } >= 0 && composed != 0;
    if backdrop == Backdrop::None || !dwm_ok || !appearance::transparency_enabled() {
        reset(window, hwnd);
        return false;
    }

    // With DWM extended across the full client area on a borderless window, drop `WS_SYSMENU`
    // so DWM does not render ghost native caption buttons behind our custom translucent titlebar
    // while keeping `WS_CAPTION`, rounded corners, drop shadow, Aero Snap, and system backdrop
    // composition intact. (Note: `undecorated_shadow` is already disabled in window attributes
    // when starting with a backdrop; only toggle it when transitioning from Solid.)
    if !window.is_decorated() {
        window.set_undecorated_shadow(false);
        set_sysmenu(hwnd, false);
    }

    // SAFETY: `hwnd` belongs to the live `window` and `SHEET_OF_GLASS` is a valid `MARGINS`.
    let extended = unsafe { DwmExtendFrameIntoClientArea(hwnd, &SHEET_OF_GLASS) };
    if extended < 0 {
        reset(window, hwnd);
        return false;
    }

    let ok = match backdrop {
        Backdrop::Acrylic => set_backdrop_attr(hwnd, DWMSBT_TRANSIENTWINDOW),
        Backdrop::Mica => {
            set_backdrop_attr(hwnd, DWMSBT_TABBEDWINDOW)
                || set_backdrop_attr(hwnd, DWMSBT_MAINWINDOW)
        }
        Backdrop::None => false,
    };
    if !ok {
        reset(window, hwnd);
    }
    ok
}

fn set_sysmenu(hwnd: HWND, enabled: bool) {
    // SAFETY: `hwnd` belongs to the live window on the UI thread.
    unsafe {
        let current = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let mask = WS_SYSMENU as isize;
        let next = if enabled {
            current | mask
        } else {
            current & !mask
        };
        if next != current {
            SetWindowLongPtrW(hwnd, GWL_STYLE, next);
            SetWindowPos(
                hwnd,
                ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED
                    | SWP_NOMOVE
                    | SWP_NOSIZE
                    | SWP_NOZORDER
                    | SWP_NOOWNERZORDER
                    | SWP_NOACTIVATE,
            );
        }
    }
}

fn set_backdrop_attr(hwnd: HWND, kind: DWM_SYSTEMBACKDROP_TYPE) -> bool {
    // SAFETY: `hwnd` is valid and `kind` has the exact `DWM_SYSTEMBACKDROP_TYPE` size expected
    // by `DWMWA_SYSTEMBACKDROP_TYPE`.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            (&raw const kind).cast(),
            size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        ) >= 0
    }
}

fn reset(window: &Window, hwnd: HWND) {
    let _ = set_backdrop_attr(hwnd, DWMSBT_NONE);
    // SAFETY: `hwnd` is valid and `NO_MARGINS` resets the extended glass frame.
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &NO_MARGINS);
    }
    if !window.is_decorated() {
        set_sysmenu(hwnd, true);
        window.set_undecorated_shadow(true);
    }
}
