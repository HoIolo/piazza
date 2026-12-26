use super::visual::{button_center, save};
use crate::{config, skin, visual::Preview, visual_fixture::fixture};
use cpui::{Context, Offscreen, accesskit::Role};
use serde_json::json;
use std::time::{Duration, Instant};

struct Page {
    app: Preview,
    ctx: Context,
    target: Offscreen,
    now: Instant,
}

impl Page {
    fn frame(&mut self) {
        self.now += Duration::from_millis(55);
        self.ctx.input.time = Some(self.now);
        self.ctx.frame(&mut self.target, &mut self.app);
    }

    fn settle(&mut self) {
        self.ctx.input.pointer = None;
        for _ in 0..7 {
            self.frame();
        }
    }

    fn click(&mut self, name: &str) {
        let point = button_center(&mut self.ctx, name);
        self.tap(point);
    }

    fn tap(&mut self, point: (f32, f32)) {
        self.ctx.input.pointer = Some(point);
        self.frame();
        self.ctx.input.down = true;
        self.ctx.input.pressed = true;
        self.frame();
        self.ctx.input.down = false;
        self.ctx.input.pressed = false;
        self.ctx.input.released = true;
        self.frame();
        self.ctx.input.released = false;
        self.settle();
    }

    fn has(&mut self, value: &str) -> bool {
        self.ctx.accessibility().nodes.iter().any(|(_, n)| {
            n.label()
                .or_else(|| n.value())
                .is_some_and(|label| label.contains(value))
        })
    }

    fn wait(&mut self, value: &str) {
        let deadline = Instant::now() + Duration::from_secs(12);
        while !self.has(value) {
            assert!(Instant::now() < deadline, "missing {value}");
            self.frame();
        }
        self.settle();
    }
}

#[test]
#[ignore = "uses isolated PIAZZA_DATA_DIR, staged Pi runtime and PIAZZA_NATIVE_PREVIEW"]
fn applies_manual_proxy_and_restores_system_without_affecting_other_settings() {
    let path = config::settings_path().unwrap();
    assert!(path.starts_with(std::env::temp_dir()));
    assert!(
        path.components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with("PiazzaLayout-"))
    );
    assert!(!path.exists());
    let initial = json!({"retry":{"enabled":false}, "other":"keep"});
    config::write_json(&path, &initial).unwrap();
    for (name, width, height, scale, dark) in [
        ("light", 1200., 820., 1., false),
        ("dark", 860., 680., 1.25, true),
    ] {
        let mut s = Page {
            app: Preview(fixture(false)),
            ctx: Context::new(skin::theme(dark)),
            target: Offscreen::new(width, height, scale).unwrap(),
            now: Instant::now(),
        };
        s.app.0.settings.cwd.clone_from(&s.app.0.cwd);
        s.app.0.settings.open_system();
        s.settle();
        let deadline = Instant::now() + Duration::from_secs(6);
        while s.has("正在读取代理配置") {
            assert!(Instant::now() < deadline);
            s.frame();
        }
        assert!(!s.has("代理地址无效"));
        save(&s.target, &format!("proxy-system-{name}"));
        s.click("自定义");
        assert!(s.has("代理地址"));
        let b = s
            .ctx
            .accessibility()
            .nodes
            .iter()
            .filter(|(_, n)| {
                matches!(n.role(), Role::TextInput | Role::ComboBox)
                    && n.placeholder() == Some("http://127.0.0.1:7890")
            })
            .filter_map(|(_, n)| n.bounds())
            .max_by(|a, b| a.x0.total_cmp(&b.x0))
            .unwrap();
        s.tap((((b.x0 + b.x1) / 2.) as f32, ((b.y0 + b.y1) / 2.) as f32));
        s.ctx.input.text = "127.0.0.1:1".into();
        s.settle();
        let before = config::read_json(&path).unwrap();
        s.click("测试连接");
        s.wait("连接被拒绝");
        assert_eq!(config::read_json(&path).unwrap(), before);
        assert!(!s.app.0.settings.take_runtime_change(true));
        save(&s.target, &format!("proxy-check-{name}"));
        s.click("应用");
        let stored = config::read_json(&path).unwrap();
        assert_eq!(stored["httpProxy"], "http://127.0.0.1:1");
        assert_eq!(stored["other"], "keep");
        assert!(!s.app.0.settings.take_runtime_change(false));
        assert!(s.app.0.settings.take_runtime_change(true));
        s.app.0.settings.open_system();
        s.settle();
        s.wait("自定义代理 · http://127.0.0.1:1");
        save(&s.target, &format!("proxy-custom-{name}"));
        s.click("跟随系统");
        let stored = config::read_json(&path).unwrap();
        assert_eq!(stored["httpProxy"], "");
        assert_eq!(stored["retry"], initial["retry"]);
        assert!(s.app.0.settings.take_runtime_change(true));
        assert!(!s.has("代理地址"));
    }
}
