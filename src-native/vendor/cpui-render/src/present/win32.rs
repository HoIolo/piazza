//! Native Win32 32bpp `BI_RGB` DIBSection presentation, preserving premultiplied alpha for
//! Windows DWM system backdrops (Acrylic / Mica) while supporting dirty-rect scrolling blits
//! and idle buffer release.

#![allow(unsafe_code)] // Win32 GDI DIBSection and BitBlt APIs

use std::mem::size_of;
use std::ptr::{self, NonNull};
use std::sync::Arc;
use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC,
    SRCCOPY, SelectObject, ValidateRect,
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::Instant;
use crate::draw::canvas::{Canvas, IRect};

/// Idle time before releasing the backing DIBSection; longer than the caret blink.
const RELEASE_IDLE: Duration = Duration::from_secs(2);

struct DibBuffer {
    mem_dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: NonNull<u32>,
    width: u32,
    height: u32,
    presented: bool,
}

impl DibBuffer {
    fn new(window_dc: HDC, width: u32, height: u32) -> Result<Self, String> {
        // SAFETY: `window_dc` is a valid window DC owned by `Presenter`.
        let mem_dc = unsafe { CreateCompatibleDC(window_dc) };
        if mem_dc.is_null() {
            return Err("CreateCompatibleDC failed".into());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                // Negative height produces a top-down 32-bit BGRA bitmap matching `0xAARRGGBB`.
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [windows_sys::Win32::Graphics::Gdi::RGBQUAD {
                rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbReserved: 0,
            }],
        };
        let mut raw: *mut core::ffi::c_void = ptr::null_mut();
        // SAFETY: `info` is fully initialized for a 32bpp `BI_RGB` DIB section and `raw` receives
        // the backing pixel pointer owned by `bitmap`.
        let bitmap = unsafe {
            CreateDIBSection(mem_dc, &info, DIB_RGB_COLORS, &mut raw, ptr::null_mut(), 0)
        };
        let Some(pixels) = (!bitmap.is_null())
            .then(|| NonNull::new(raw.cast::<u32>()))
            .flatten()
        else {
            // SAFETY: `mem_dc` was created above; clean up on failure.
            unsafe {
                if !bitmap.is_null() {
                    DeleteObject(bitmap.cast());
                }
                DeleteDC(mem_dc);
            }
            return Err("CreateDIBSection failed".into());
        };
        // SAFETY: `mem_dc` and `bitmap` are valid and owned exclusively by `DibBuffer`.
        let previous = unsafe { SelectObject(mem_dc, bitmap.cast()) };
        Ok(Self {
            mem_dc,
            bitmap,
            previous,
            pixels,
            width,
            height,
            presented: false,
        })
    }

    fn pixels_mut(&mut self) -> &mut [u32] {
        let len = self.width as usize * self.height as usize;
        // SAFETY: `pixels` points to `width * height` `u32` elements allocated by
        // `CreateDIBSection` and remains valid until `self.bitmap` is deleted in `Drop`.
        unsafe { std::slice::from_raw_parts_mut(self.pixels.as_ptr(), len) }
    }
}

impl Drop for DibBuffer {
    fn drop(&mut self) {
        // SAFETY: restores the original object before deleting the DIBSection and memory DC.
        unsafe {
            if !self.previous.is_null() {
                SelectObject(self.mem_dc, self.previous);
            }
            DeleteObject(self.bitmap.cast());
            DeleteDC(self.mem_dc);
        }
    }
}

pub(crate) struct Presenter {
    _window: Arc<Window>,
    hwnd: HWND,
    window_dc: HDC,
    buffer: Option<DibBuffer>,
    /// At least 1, in physical pixels.
    width: u32,
    /// At least 1, in physical pixels.
    height: u32,
    /// `None` when released or never presented.
    presented: Option<Instant>,
    pub(crate) scrolling: bool,
}

impl Presenter {
    /// # Errors
    ///
    /// Fails if the window handle is not Win32 or `GetDC` fails.
    pub(crate) fn new(window: &Arc<Window>) -> Result<Self, String> {
        let raw = window.window_handle().map_err(|e| e.to_string())?.as_raw();
        let RawWindowHandle::Win32(handle) = raw else {
            return Err("a Win32 window handle is required".into());
        };
        let hwnd = handle.hwnd.get() as HWND;
        // SAFETY: `hwnd` belongs to the live `window`, which `Presenter` retains via `_window`.
        let window_dc = unsafe { GetDC(hwnd) };
        if window_dc.is_null() {
            return Err("GetDC failed".into());
        }
        let mut presenter = Self {
            _window: Arc::clone(window),
            hwnd,
            window_dc,
            buffer: None,
            width: 1,
            height: 1,
            presented: None,
            scrolling: false,
        };
        let size = super::surface_size(window);
        presenter.resize(size.width, size.height, window.scale_factor());
        Ok(presenter)
    }

    /// Sizes below 1 become 1. A released buffer picks the new size up on the next frame.
    pub(crate) fn resize(&mut self, width: u32, height: u32, _scale: f64) {
        let (width, height) = (width.max(1), height.max(1));
        self.presented = None;
        if (width, height) != (self.width, self.height) {
            self.width = width;
            self.height = height;
            self.buffer = None;
        }
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Draws into the 32bpp `BI_RGB` DIBSection and blits it to the window DC.
    pub(crate) fn frame(
        &mut self,
        paint: impl FnOnce(Canvas<'_>, Option<u32>) -> Option<IRect>,
    ) -> bool {
        let (width, height) = (self.width, self.height);
        if self
            .buffer
            .as_ref()
            .is_none_or(|b| b.width != width || b.height != height)
        {
            match DibBuffer::new(self.window_dc, width, height) {
                Ok(buffer) => self.buffer = Some(buffer),
                Err(_) => return true,
            }
        }
        let Some(buffer) = self.buffer.as_mut() else {
            return true;
        };
        let age = buffer.presented.then_some(1);
        let painted = paint(
            Canvas::new(
                buffer.pixels_mut(),
                width as usize,
                height as usize,
                width as usize,
            ),
            age,
        );
        let recent = self
            .presented
            .is_some_and(|at| at.elapsed() < Duration::from_millis(50));
        let (x, y, w, h) = if self.scrolling
            && recent
            && age == Some(1)
            && let Some(rect) = painted.filter(|r| !r.is_empty())
        {
            (rect.x0, rect.y0, rect.x1 - rect.x0, rect.y1 - rect.y0)
        } else {
            (0, 0, width as i32, height as i32)
        };
        // SAFETY: `window_dc` and `buffer.mem_dc` are valid DCs with matching dimensions; `BitBlt`
        // with `SRCCOPY` copies all 32 bits (including premultiplied alpha) into the DWM surface,
        // `ValidateRect` completes painting, and `GdiFlush` ensures GDI finishes reading the DIB
        // before the next frame modifies its pixels.
        let ok = unsafe {
            let blitted = BitBlt(self.window_dc, x, y, w, h, buffer.mem_dc, x, y, SRCCOPY);
            ValidateRect(self.hwnd, ptr::null());
            GdiFlush();
            blitted != 0
        };
        buffer.presented = ok;
        self.presented = ok.then(Instant::now);
        true
    }

    pub(crate) fn purgeable_at(&self) -> Option<Instant> {
        self.buffer
            .as_ref()
            .and(self.presented)
            .map(|at| at + RELEASE_IDLE)
    }

    pub(crate) fn make_idle_purgeable(&mut self) {
        if self.purgeable_at().is_some_and(|at| Instant::now() >= at) {
            self.release_now();
        }
    }

    pub(crate) fn release_now(&mut self) {
        self.buffer = None;
        self.presented = None;
    }

    pub(crate) fn set_foreground(&mut self, _foreground: bool) {}

    pub(crate) fn set_opaque(&mut self, _opaque: bool) {}

    pub(crate) fn take_reclaimed(&mut self) -> u32 {
        0
    }

    pub(crate) fn retains(&self) -> bool {
        false
    }

    pub(crate) fn set_occluded(&mut self, occluded: bool) -> bool {
        if occluded {
            self.release_now();
        } else {
            self.presented = None;
        }
        false
    }
}

impl Drop for Presenter {
    fn drop(&mut self) {
        // Release the backing DIB before releasing the window DC.
        self.buffer = None;
        // SAFETY: `window_dc` was acquired from `GetDC(self.hwnd)` and `self._window` keeps `hwnd`
        // alive until after `Drop::drop` finishes.
        unsafe {
            ReleaseDC(self.hwnd, self.window_dc);
        }
    }
}
