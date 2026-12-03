use cpui::{Color, CursorIcon, Rect, Sizing, Stroke, Ui};

pub use crate::composer_context_pills::context_pills;
use crate::skin;

pub fn thinking_label(level: &str) -> &'static str {
    match level {
        "off" => "关闭",
        "minimal" => "最低",
        "low" => "低",
        "medium" => "中",
        "high" => "高",
        "xhigh" => "极高",
        "max" => "最高",
        _ => "",
    }
}

pub fn thinking_short(level: &str) -> Option<&'static str> {
    (level != "off")
        .then(|| thinking_label(level))
        .filter(|s| !s.is_empty())
}

pub fn header_tag(levels: &[String], level: &str) -> Option<&'static str> {
    (levels.len() > 1)
        .then(|| thinking_label(level))
        .filter(|s| !s.is_empty())
}

/// Exact Codex LevelSlider: 24px blue-filled pill track + 4px tick dots + 28px white circular thumb.
pub fn level_slider(ui: &mut Ui<'_>, levels: &[String], current: &str) -> Option<String> {
    let colors = skin::palette(ui.theme().is_dark());
    if levels.len() <= 1 {
        ui.row().w_fill().px(10.0).py(6.0).children(|ui| {
            ui.text("该模型不支持调节推理强度")
                .text_size(12.0)
                .text_color(colors.tertiary);
        });
        return None;
    }
    let index = levels.iter().position(|c| c == current).unwrap_or(0);
    let last = (levels.len() - 1) as f32;
    let ratio = index as f32 / last;
    let (mut picked, mut canvas_w) = (None, 230.0_f32);
    let resp = ui.row().w_fill().px(8.0).pt(2.0).pb(8.0).children(|ui| {
        ui.canvas(Sizing::FILL, 32.0).paint(|p| {
            let (w, h) = p.size();
            canvas_w = w;
            if w <= 28.0 {
                return;
            }
            let (ty, cx) = ((h - 24.0) * 0.5, 14.0 + ratio * (w - 28.0));
            p.rounded(Rect::new(0.0, ty, w, 24.0), 12.0, colors.slider_track);
            if index > 0 {
                let fill_w = if index + 1 == levels.len() { w } else { cx };
                p.rounded(Rect::new(0.0, ty, fill_w, 24.0), 12.0, colors.blue);
            }
            for i in 0..levels.len() {
                if i == index {
                    continue;
                }
                let tx = 14.0 + (i as f32 / last) * (w - 28.0);
                let dot = if i < index {
                    colors.slider_tick_on
                } else {
                    colors.slider_tick
                };
                p.rounded(Rect::new(tx - 2.0, h * 0.5 - 2.0, 4.0, 4.0), 2.0, dot);
            }
            let r = if p.response().hovered() || p.response().pressed() {
                14.5
            } else {
                14.0
            };
            p.rounded(
                Rect::new(cx - r, h * 0.5 - r + 1.0, r * 2.0, r * 2.0),
                r,
                Color::hex(0x000000).alpha(0.14),
            );
            p.rounded(
                Rect::new(cx - r, h * 0.5 - r, r * 2.0, r * 2.0),
                r,
                Color::hex(0xffffff),
            );
            p.strokes(
                &[Stroke::Circle(cx, h * 0.5, r - 0.5)],
                0.8,
                colors.border_strong,
            );
        })
    });
    if resp.hovered() || resp.pressed() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if (resp.clicked() || resp.pressed())
        && canvas_w > 28.0
        && let Some((px, _)) = ui.input().pointer
    {
        let t = ((px - resp.rect().x - 14.0) / (canvas_w - 28.0)).clamp(0.0, 1.0);
        let target = (t * last).round() as usize;
        if target != index {
            picked = Some(levels[target].clone());
        }
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_react_thinking_labels_including_xhigh_and_max() {
        assert_eq!(thinking_short("off"), None);
        assert_eq!(thinking_short("minimal"), Some("最低"));
        assert_eq!(thinking_short("low"), Some("低"));
        assert_eq!(thinking_short("medium"), Some("中"));
        assert_eq!(thinking_short("high"), Some("高"));
        assert_eq!(thinking_short("xhigh"), Some("极高"));
        assert_eq!(thinking_short("max"), Some("最高"));
        let levels = vec!["off".into(), "low".into(), "high".into(), "max".into()];
        assert_eq!(header_tag(&levels, "off"), Some("关闭"));
        assert_eq!(header_tag(&levels, "max"), Some("最高"));
        assert_eq!(header_tag(&["off".into()], "off"), None);
    }
}
