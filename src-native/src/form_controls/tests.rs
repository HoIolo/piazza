use std::time::{Duration, Instant};

use cpui::{App, Context, Offscreen, Ui};

use crate::{form_controls, skin};

const CATEGORIES: [(&str, &str); 3] = [
    ("general", "通用"),
    ("preference", "偏好"),
    ("gotcha", "踩坑"),
];

struct MemoryFormScene {
    opened: bool,
    title: String,
    category: String,
    summary: String,
    content: String,
    search: String,
    api_key: String,
}

impl MemoryFormScene {
    fn sample() -> Self {
        Self {
            opened: false,
            title: "Wallpaper Engine spine 网页壁纸".into(),
            category: "gotcha".into(),
            summary: "整体旋转要连 #hotzone-layer 一起转".into(),
            content: "- 后台验证可 `python3 -m http.server`。".into(),
            search: "wallpaper".into(),
            api_key: "sk-demo-secret".into(),
        }
    }
}

impl App for MemoryFormScene {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if !self.opened {
            self.opened = true;
            ui.open_dialog("preview-memory");
        }
        let bg = skin::palette(ui.theme().is_dark()).canvas;
        ui.column()
            .w_fill()
            .h_fill()
            .bg(bg)
            .p(24.0)
            .gap(12.0)
            .children(|ui| {
                form_controls::search_input(ui, &mut self.search, "搜索")
                    .w(240.0)
                    .show();
                form_controls::text_input(ui, &mut self.api_key)
                    .password()
                    .revealable()
                    .w(240.0)
                    .show();
            });
        ui.dialog("preview-memory")
            .title("编辑记忆")
            .children(|ui| {
                ui.column().w_fill().gap(14.0).children(|ui| {
                    form_controls::field(ui, "标题", None, |ui| {
                        form_controls::text_input(ui, &mut self.title).show();
                    });
                    form_controls::field(ui, "分类", None, |ui| {
                        let mut cur = self.category.as_str();
                        if form_controls::select(ui, &mut cur, &CATEGORIES)
                            .full_width()
                            .show()
                        {
                            self.category = cur.to_owned();
                        }
                    });
                    form_controls::field(
                        ui,
                        "一句话摘要",
                        Some("留空则自动取正文首行"),
                        |ui| {
                            form_controls::text_input(ui, &mut self.summary)
                                .autofocus()
                                .show();
                        },
                    );
                    form_controls::field(ui, "记忆内容", None, |ui| {
                        form_controls::textarea(ui, &mut self.content)
                            .rows(5)
                            .show();
                    });
                    let _ = form_controls::footer(ui, None, "保存");
                });
            });
    }
}

fn click_at<A: App>(
    ctx: &mut Context,
    target: &mut Offscreen,
    app: &mut A,
    start: Instant,
    ms: u64,
    pos: (f32, f32),
) {
    ctx.input.pointer = Some(pos);
    (ctx.input.pressed, ctx.input.down) = (true, true);
    ctx.input.time = Some(start + Duration::from_millis(ms));
    ctx.frame(target, app);
    (ctx.input.pressed, ctx.input.down, ctx.input.released) = (false, false, true);
    ctx.input.time = Some(start + Duration::from_millis(ms + 20));
    ctx.frame(target, app);
    ctx.input.released = false;
    ctx.input.time = Some(start + Duration::from_millis(ms + 60));
    ctx.frame(target, app);
}

#[test]
fn unified_form_controls_render_and_accept_typing_and_select() {
    let mut scene = MemoryFormScene::sample();
    let mut ctx = Context::new(skin::theme(false));
    let mut target = Offscreen::new(960.0, 760.0, 1.0).unwrap();
    let start = Instant::now();
    for i in 0..4 {
        ctx.input.time = Some(start + Duration::from_millis(i * 20));
        ctx.frame(&mut target, &mut scene);
    }
    ctx.input.text = "OK".into();
    ctx.input.time = Some(start + Duration::from_millis(100));
    ctx.frame(&mut target, &mut scene);
    assert!(scene.summary.ends_with("OK"));
    click_at(
        &mut ctx,
        &mut target,
        &mut scene,
        start,
        140,
        (480.0, 290.0),
    );
    click_at(
        &mut ctx,
        &mut target,
        &mut scene,
        start,
        240,
        (480.0, 330.0),
    );
    assert_eq!(scene.category, "general");
}
