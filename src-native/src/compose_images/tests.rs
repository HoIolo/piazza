use base64::Engine;
use cpui::{App, Bitmap, Context, Key, Offscreen, Shortcut, Ui};

use crate::{
    chat_ui::types::{Message, MessageImage},
    image_lightbox::{self, LightboxImage},
    skin,
    visual::Preview,
    visual_fixture::fixture,
};

#[test]
fn focused_textarea_still_sees_raw_paste_shortcut() {
    struct Probe {
        draft: String,
        focused: bool,
        saw_paste: bool,
    }
    impl App for Probe {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let ta = ui
                .textarea(&mut self.draft)
                .multiline(2)
                .w(300.0)
                .response();
            if !self.focused {
                ui.focus(&ta);
            }
            self.focused = ta.focused();
            if ta.focused() && ui.input().shortcuts.contains(&Shortcut::command('v')) {
                self.saw_paste = true;
            }
        }
    }
    let mut app = Probe {
        draft: String::new(),
        focused: false,
        saw_paste: false,
    };
    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(400.0, 200.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut app);
    ctx.frame(&mut target, &mut app);
    assert!(app.focused);
    ctx.input.shortcuts.push(Shortcut::command('v'));
    ctx.frame(&mut target, &mut app);
    assert!(app.saw_paste);
}

#[test]
fn pasted_png_user_message_images_and_lightbox_render_cleanly() {
    let mut app = fixture(false);
    let png = include_bytes!("../../../src-tauri/icons/128x128.png").to_vec();
    assert!(app.chat.images.can_add(true));
    assert!(
        app.chat
            .images
            .add_png_bytes("image.png".into(), png.clone())
    );
    assert!(app.chat.images.has_images());
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    app.chat.messages = vec![
        Message {
            role: "user".into(),
            text: "文件：\"C:\\\\demo\\\\wallpaper.html\"\n\n如图，两边都是黑的，帮我调整一下"
                .into(),
            images: vec![MessageImage {
                history_ref: None,
                mime_type: "image/png".into(),
                data: b64.into(),
            }],
            timestamp: Some(1_733_145_600_000),
            ..Message::default()
        },
        Message {
            role: "assistant".into(),
            text: "我先检查 wallpaper.html 的布局与缩放参数。".into(),
            ..Message::default()
        },
    ];
    let mut pv = Preview(app);
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1000.0, 640.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut pv);
    ctx.frame(&mut target, &mut pv);
    if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
        let f = target.snapshot();
        let _ = crate::visual::write_preview(
            &std::path::Path::new(&dir).join("user-msg-images.ppm"),
            f.width,
            f.height,
            &f.pixels,
        );
    }

    let bmp = Bitmap::from_png(&png).unwrap();
    image_lightbox::open(
        vec![
            LightboxImage {
                name: "image-1.png".into(),
                bitmap: bmp.clone(),
                raw_bytes: png.clone(),
            },
            LightboxImage {
                name: "image-2.png".into(),
                bitmap: bmp,
                raw_bytes: png,
            },
        ],
        0,
    );
    assert!(image_lightbox::is_open());
    ctx.frame(&mut target, &mut pv);
    ctx.frame(&mut target, &mut pv);
    if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
        let f = target.snapshot();
        let _ = crate::visual::write_preview(
            &std::path::Path::new(&dir).join("image-lightbox.ppm"),
            f.width,
            f.height,
            &f.pixels,
        );
    }
    ctx.input.keys.push(Key::Escape);
    ctx.frame(&mut target, &mut pv);
    assert!(!image_lightbox::is_open());
}

#[test]
fn composer_textarea_keeps_focus_when_image_tray_toggles() {
    let mut app = fixture(false);
    let png = include_bytes!("../../../src-tauri/icons/128x128.png").to_vec();
    app.chat.focus_draft_end = true;
    let mut pv = Preview(app);
    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(1000.0, 640.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut pv);
    ctx.frame(&mut target, &mut pv);
    ctx.input.text.push_str("a");
    ctx.frame(&mut target, &mut pv);
    assert_eq!(pv.0.chat.draft, "a");

    // Adding an image toggles the tray from empty -> visible; textarea must keep focus.
    assert!(pv.0.chat.images.add_png_bytes("image.png".into(), png));
    ctx.frame(&mut target, &mut pv);
    ctx.input.text.push_str("b");
    ctx.frame(&mut target, &mut pv);
    assert_eq!(pv.0.chat.draft, "ab");

    // Removing the last image toggles tray visible -> empty; textarea must still keep focus.
    pv.0.chat.images.clear();
    ctx.frame(&mut target, &mut pv);
    ctx.input.text.push_str("c");
    ctx.frame(&mut target, &mut pv);
    assert_eq!(pv.0.chat.draft, "abc");
}
