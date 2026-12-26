use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use cpui::{Context, Offscreen, accesskit::Role};

use crate::{config, skin, visual::Preview, visual_fixture::fixture};

#[test]
#[ignore = "renders settings into PIAZZA_NATIVE_PREVIEW with an isolated PIAZZA_DATA_DIR"]
fn capture_settings() {
    let data = PathBuf::from(std::env::var_os("PIAZZA_DATA_DIR").unwrap());
    assert!(data.starts_with(std::env::temp_dir()));
    assert!(
        data.components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with("PiazzaLayout-"))
    );
    let path = config::models_path().unwrap();
    assert!(path.starts_with(&data) && !path.exists());
    let doc = serde_json::json!({"providers": {"demo": {
        "name": "示例服务商", "api": "openai-completions",
        "baseUrl": "https://example.invalid/v1", "apiKey": "preview",
        "models": [{"id":"deepseek-v4-flash", "name":"DeepSeek Flash",
                    "contextWindow":128000, "maxTokens":8192, "reasoning":true, "input":["text","image"]}]
    }}});
    config::write_json(&path, &doc).unwrap();
    for (name, dark, scale) in [
        ("light", false, 1.0),
        ("dark", true, 1.0),
        ("scaled", false, 1.25),
    ] {
        capture(name, dark, scale);
    }
}

fn capture(name: &str, dark: bool, scale: f32) {
    let mut app = Preview(fixture(false));
    app.0.settings.open_default();
    let mut ctx = Context::new(skin::theme(dark));
    let mut target = Offscreen::new(1200.0, 820.0, scale).unwrap();
    let start = Instant::now();
    for (i, (page, button)) in [
        ("appearance", None),
        ("system", Some("运行时与系统")),
        ("memory", Some("记忆")),
        ("dialog", Some("新建记忆")),
        ("", Some("取消")),
        ("providers", None),
        ("add-provider", Some("添加自定义服务商")),
        ("", Some("关闭抽屉")),
        ("provider", Some("编辑服务商")),
        ("", Some("显示密码")),
        ("", Some("隐藏密码")),
        ("", Some("关闭抽屉")),
        ("model", Some("编辑模型")),
        ("thinking", Some("自定义思考档位")),
        ("", Some("自定义思考档位")),
        ("", Some("保存")),
    ]
    .into_iter()
    .enumerate()
    {
        if page == "providers" {
            // Bypass the accounts worker and render only the isolated sample.
            app.0.settings.open_tab("models");
            app.0.settings.panes.models.preview_providers();
        }
        ctx.input.pointer = button.map(|label| button_center(&mut ctx, label));
        for frame in 0..16 {
            ctx.input.time = Some(start + Duration::from_millis((i as u64 * 16 + frame) * 20));
            ctx.input.down = button.is_some() && frame == 1;
            ctx.input.pressed = ctx.input.down;
            ctx.input.released = button.is_some() && frame == 2;
            ctx.frame(&mut target, &mut app);
        }
        if !page.is_empty() {
            save(&target, &format!("{name}-{page}"));
        }
    }
    button_center(&mut ctx, "编辑模型");
    assert!(app.0.settings.take_runtime_change(true));
}

pub(super) fn button_center(ctx: &mut Context, label: &str) -> (f32, f32) {
    let tree = ctx.accessibility();
    let (_, node) = tree
        .nodes
        .iter()
        .find(|(_, n)| n.role() == Role::Button && n.label() == Some(label))
        .unwrap_or_else(|| panic!("missing {label}"));
    let b = node.bounds().unwrap();
    (((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
}

pub(crate) fn save(target: &Offscreen, name: &str) {
    let dir = PathBuf::from(std::env::var_os("PIAZZA_NATIVE_PREVIEW").unwrap());
    let frame = target.snapshot();
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), frame.width, frame.height);
    enc.set_color(png::ColorType::Rgb);
    let mut writer = enc.write_header().unwrap();
    let mut rgb = Vec::with_capacity(frame.pixels.len() * 3);
    for pixel in &frame.pixels {
        rgb.extend_from_slice(&pixel.to_be_bytes()[1..]);
    }
    writer.write_image_data(&rgb).unwrap();
}
