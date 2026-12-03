#[cfg(windows)]
mod dib;
#[cfg(target_os = "macos")]
mod macos;

use std::path::PathBuf;

pub enum ClipboardPayload {
    ImagePng { name: String, bytes: Vec<u8> },
    Files(Vec<PathBuf>),
}

pub fn read() -> Option<ClipboardPayload> {
    #[cfg(windows)]
    {
        win::read()
    }
    #[cfg(target_os = "macos")]
    {
        macos::read()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

#[cfg(windows)]
mod win {
    use std::path::PathBuf;

    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};

    use super::{ClipboardPayload, dib::dib_to_png};

    const CF_DIB: u32 = 8;
    const CF_HDROP: u32 = 15;
    const CF_DIBV5: u32 = 17;

    pub fn read() -> Option<ClipboardPayload> {
        let mut opened = false;
        for attempt in 0..5 {
            if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                opened = true;
                break;
            }
            if attempt < 4 {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        if !opened {
            return None;
        }
        let result = read_open();
        unsafe {
            CloseClipboard();
        }
        result
    }

    fn read_open() -> Option<ClipboardPayload> {
        let png_name: Vec<u16> = "PNG\0".encode_utf16().collect();
        let png_fmt = unsafe { RegisterClipboardFormatW(png_name.as_ptr()) };
        if png_fmt != 0
            && let Some(bytes) = copy_global(png_fmt)
            && bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        {
            return Some(ClipboardPayload::ImagePng {
                name: "image.png".into(),
                bytes,
            });
        }
        if let Some(files) = read_hdrop()
            && !files.is_empty()
        {
            return Some(ClipboardPayload::Files(files));
        }
        for fmt in [CF_DIBV5, CF_DIB] {
            if let Some(dib) = copy_global(fmt)
                && let Some(bytes) = dib_to_png(&dib)
            {
                return Some(ClipboardPayload::ImagePng {
                    name: "image.png".into(),
                    bytes,
                });
            }
        }
        None
    }

    fn copy_global(format: u32) -> Option<Vec<u8>> {
        unsafe {
            let handle = GetClipboardData(format);
            if handle.is_null() {
                return None;
            }
            let size = GlobalSize(handle);
            if size == 0 {
                return None;
            }
            let ptr = GlobalLock(handle).cast::<u8>();
            if ptr.is_null() {
                return None;
            }
            let data = std::slice::from_raw_parts(ptr, size).to_vec();
            GlobalUnlock(handle);
            Some(data)
        }
    }

    fn read_hdrop() -> Option<Vec<PathBuf>> {
        unsafe {
            let handle = GetClipboardData(CF_HDROP);
            if handle.is_null() {
                return None;
            }
            let hdrop = handle as HDROP;
            let count = DragQueryFileW(hdrop, u32::MAX, std::ptr::null_mut(), 0);
            let mut out = Vec::with_capacity(count as usize);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, std::ptr::null_mut(), 0);
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; len as usize + 1];
                let got = DragQueryFileW(hdrop, i, buf.as_mut_ptr(), buf.len() as u32);
                if got > 0 {
                    out.push(PathBuf::from(String::from_utf16_lossy(
                        &buf[..got as usize],
                    )));
                }
            }
            Some(out)
        }
    }
}
