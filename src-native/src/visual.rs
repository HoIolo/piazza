use std::{
    fs::File,
    io::{self, Write},
    path::Path,
};

use cpui::{App, Context, Offscreen, Ui};

use crate::{app::Piazza, skin, visual_fixture::fixture};

pub struct Preview(pub Piazza);

impl App for Preview {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.0.render_scene(ui);
    }
}

#[test]
#[ignore = "generates offscreen previews in PIAZZA_NATIVE_PREVIEW"]
fn capture() {
    let Some(directory) = std::env::var_os("PIAZZA_NATIVE_PREVIEW") else {
        panic!("set PIAZZA_NATIVE_PREVIEW to a local output directory");
    };
    let dir = Path::new(&directory);
    let cases: [(&str, bool, fn() -> Piazza); 9] = [
        ("light-welcome", false, || fixture(false)),
        ("dark-chat", true, || fixture(true)),
        ("light-right-panel", false, || {
            let mut app = fixture(true);
            app.panel.open = true;
            app
        }),
        ("dark-right-panel", true, || {
            let mut app = fixture(true);
            app.panel.open = true;
            app
        }),
        ("light-settings", false, || {
            let mut app = fixture(false);
            app.settings.open_default();
            app
        }),
        ("dark-settings", true, || {
            let mut app = fixture(false);
            app.settings.open_default();
            app
        }),
        ("light-settings-system", false, || {
            let mut app = fixture(false);
            app.settings.open_system();
            app
        }),
        ("light-agent", false, || {
            let mut app = fixture(false);
            app.cwd = std::env::current_dir()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            app.agent_mode = true;
            app
        }),
        ("light-workbench", false, || {
            let mut app = fixture(false);
            app.cwd = std::env::current_dir()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            app.workbench.open = true;
            app
        }),
    ];
    for (name, dark, make) in cases {
        let mut preview = Preview(make());
        let mut context = Context::new(skin::theme(dark));
        let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
        let start = std::time::Instant::now();
        for i in 0..18 {
            context.input.time = Some(start + std::time::Duration::from_millis(i * 20));
            context.frame(&mut target, &mut preview);
        }
        let frame = target.snapshot();
        assert_eq!((frame.width, frame.height), (1200, 820));
        write_preview(
            &dir.join(format!("{name}.ppm")),
            frame.width,
            frame.height,
            &frame.pixels,
        )
        .unwrap();
    }
    crate::visual_sidebar::capture_interactions(dir);
    crate::visual_composer::capture_composer_views(dir);
    crate::chat_ui::visual_chat::capture_chat_views(dir);
    crate::workbench::visual_agent::capture_agent_views(dir);
}

pub fn write_preview(path: &Path, width: u32, height: u32, pixels: &[u32]) -> io::Result<()> {
    let mut file = io::BufWriter::new(File::create(path)?);
    write!(file, "P6\n{width} {height}\n255\n")?;
    for pixel in pixels {
        file.write_all(&pixel.to_be_bytes()[1..])?;
    }
    Ok(())
}
