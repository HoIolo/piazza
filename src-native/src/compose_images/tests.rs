use cpui::{App, Context, Offscreen, Shortcut, Ui};

use crate::{skin, visual::Preview, visual_fixture::fixture};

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
fn pasted_png_renders_thumbnail_tray_and_builds_payload() {
    let mut app = fixture(false);
    let png = include_bytes!("../../../src-tauri/icons/128x128.png").to_vec();
    assert!(app.chat.images.add_png_bytes("image.png".into(), png));
    assert!(app.chat.images.has_images());
    let payload = app.chat.images.content();
    assert_eq!(payload.len(), 1);
    assert_eq!(payload[0]["mimeType"], "image/png");
    let mut pv = Preview(app);
    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(1000.0, 640.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut pv);
    ctx.frame(&mut target, &mut pv);
    if let Some(dir) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") {
        let f = target.snapshot();
        let _ = crate::visual::write_preview(
            &std::path::Path::new(&dir).join("composer-image-tray.ppm"),
            f.width,
            f.height,
            &f.pixels,
        );
    }
}
