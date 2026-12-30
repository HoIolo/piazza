use std::ffi::{CStr, c_char};

use objc2::{class, msg_send, runtime::AnyObject};

use super::ClipboardPayload;

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSPasteboardTypePNG: &'static AnyObject;
    static NSPasteboardTypeTIFF: &'static AnyObject;
    static NSPasteboardTypeFileURL: &'static AnyObject;
}

pub fn read() -> Option<ClipboardPayload> {
    unsafe {
        let board: *mut AnyObject = msg_send![class!(NSPasteboard), generalPasteboard];
        if board.is_null() {
            return None;
        }
        let png: *mut AnyObject = msg_send![board, dataForType: NSPasteboardTypePNG];
        if let Some(bytes) = ns_data_bytes(png)
            && bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        {
            return Some(ClipboardPayload::ImagePng {
                name: "image.png".into(),
                bytes,
            });
        }
        let tiff: *mut AnyObject = msg_send![board, dataForType: NSPasteboardTypeTIFF];
        if !tiff.is_null() {
            let rep: *mut AnyObject = msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff];
            if !rep.is_null() {
                let props: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
                let data: *mut AnyObject =
                    msg_send![rep, representationUsingType: 4usize, properties: props];
                if let Some(bytes) = ns_data_bytes(data) {
                    return Some(ClipboardPayload::ImagePng {
                        name: "image.png".into(),
                        bytes,
                    });
                }
            }
        }
        let url_str: *mut AnyObject = msg_send![board, stringForType: NSPasteboardTypeFileURL];
        if !url_str.is_null() {
            let utf8: *const c_char = msg_send![url_str, UTF8String];
            if !utf8.is_null()
                && let Ok(s) = CStr::from_ptr(utf8).to_str()
                && let Ok(u) = url::Url::parse(s)
                && let Ok(path) = u.to_file_path()
            {
                return Some(ClipboardPayload::Files(vec![path]));
            }
        }
        None
    }
}

unsafe fn ns_data_bytes(data: *mut AnyObject) -> Option<Vec<u8>> {
    if data.is_null() {
        return None;
    }
    let len: usize = msg_send![data, length];
    let ptr: *const u8 = msg_send![data, bytes];
    if len == 0 || ptr.is_null() {
        return None;
    }
    unsafe { Some(std::slice::from_raw_parts(ptr, len).to_vec()) }
}
