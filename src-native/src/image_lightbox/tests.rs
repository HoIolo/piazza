use base64::Engine;
use cpui::{Context, Key, Offscreen};

use crate::{
    chat_ui::types::{Message, MessageImage},
    image_lightbox, skin,
    visual::Preview,
    visual_fixture::fixture,
};

#[test]
fn clicking_composer_and_message_thumbnails_opens_lightbox() {
    let mut app = fixture(false);
    let png = include_bytes!("../../../src-tauri/icons/128x128.png").to_vec();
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
