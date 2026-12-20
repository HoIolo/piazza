use crate::{
    skin,
    visual::{Preview, write_preview},
    visual_fixture::fixture,
};
use cpui::{Context, Offscreen};

#[test]
#[ignore = "writes sidebar renders to PIAZZA_NATIVE_PREVIEW"]
fn capture_sidebar_icons() {
    let dir = std::path::PathBuf::from(std::env::var_os("PIAZZA_NATIVE_PREVIEW").unwrap());
    for (name, dark, scale, agent) in [
        ("light", false, 1.0, false),
        ("dark", true, 1.0, false),
        ("scaled", false, 1.5, false),
        ("agent", false, 1.25, true),
    ] {
        let mut app = Preview(fixture(true));
        app.0.agent_mode = agent;
        let mut ctx = Context::new(skin::theme(dark));
        let mut target = Offscreen::new(1000.0, 640.0, scale).unwrap();
        for _ in 0..3 {
            ctx.frame(&mut target, &mut app);
        }
        let shot = target.snapshot();
        let width = (app.0.sidebar.width * scale).round() as usize;
        let pixels: Vec<u32> = shot
            .pixels
            .chunks_exact(shot.width as usize)
            .flat_map(|row| &row[..width])
            .copied()
            .collect();
        write_preview(
            &dir.join(format!("sidebar-{name}.ppm")),
            width as u32,
            shot.height,
            &pixels,
        )
        .unwrap();
    }
}
