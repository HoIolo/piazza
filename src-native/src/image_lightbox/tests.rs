use base64::Engine;
use cpui::{Context, Key, Offscreen};

use crate::{
    chat_ui::types::{Message, MessageImage},
    image_lightbox, skin,
    visual::Preview,
    visual_fixture::fixture,
};

#[test]
fn gallery_skips_bad_data_without_changing_the_original_download_number() {
    use super::gallery::Gallery;
    use std::sync::Arc;

    let png = Arc::new(
        base64::engine::general_purpose::STANDARD.encode(include_bytes!("../../icons/128x128.png")),
    );
    let sources = vec![(1, png.clone()), (2, Arc::new("bad".into())), (3, png)];
    assert!(Gallery::encoded(sources.clone(), 0).is_none());
    assert!(Gallery::encoded(sources.clone(), 2).is_none());
    let mut gallery = Gallery::encoded(sources, 3).unwrap();
    assert_eq!(gallery.current.name, "image-4.png");
    assert!(gallery.step(-1));
    assert_eq!((gallery.index, gallery.len()), (0, 2));
    assert_eq!(gallery.current.name, "image-2.png");
    assert!(!gallery.step(-1));
    assert!(gallery.step(1));
    assert_eq!(gallery.current.name, "image-4.png");
}

#[test]
fn clicking_composer_and_message_thumbnails_opens_lightbox() {
    let mut app = fixture(false);
    let png = include_bytes!("../../icons/128x128.png").to_vec();
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    assert!(app.chat.images.add_png_bytes("image.png".into(), png));
    app.chat.messages = vec![Message {
        role: "user".into(),
        text: "看看截图".into(),
        images: vec![MessageImage {
            history_ref: None,
            mime_type: "image/png".into(),
            data: b64.into(),
        }],
        ..Message::default()
    }];
    let mut pv = Preview(app);
    let mut ctx = Context::new(cpui::Theme {
        motion: 0.0,
        ..skin::theme(false)
    });
    let mut target = Offscreen::new(1000.0, 640.0, 1.0).unwrap();
    for _ in 0..3 {
        ctx.frame(&mut target, &mut pv);
    }
    let click = |ctx: &mut Context, target: &mut Offscreen, pv: &mut Preview, pt: (f32, f32)| {
        ctx.input.pointer = Some(pt);
        ctx.frame(target, pv);
        ctx.input.down = true;
        ctx.input.pressed = true;
        ctx.frame(target, pv);
        ctx.input.down = false;
        ctx.input.pressed = false;
        ctx.input.released = true;
        ctx.frame(target, pv);
        ctx.input.released = false;
    };
    assert!(!image_lightbox::is_open());
    click(&mut ctx, &mut target, &mut pv, (340.0, 470.0));
    assert!(
        image_lightbox::is_open(),
        "composer thumbnail click must open lightbox"
    );
    ctx.input.keys.push(Key::Escape);
    ctx.frame(&mut target, &mut pv);
    assert!(!image_lightbox::is_open());

    click(&mut ctx, &mut target, &mut pv, (935.0, 105.0));
    assert!(
        image_lightbox::is_open(),
        "user message thumbnail click must open lightbox"
    );
    ctx.input.keys.push(Key::Escape);
    ctx.frame(&mut target, &mut pv);
    assert!(!image_lightbox::is_open());
}
