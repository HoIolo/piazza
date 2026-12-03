use std::time::{Duration, Instant};

use cpui::{IconName, Ui};
use serde_json::Value;

use crate::{skin, skin_presets::Customization, skin_tokens::px};
pub(super) fn footer(
    ui: &mut Ui<'_>,
    config: &mut Customization,
    notice: &mut Option<(&'static str, Instant)>,
) {
    let layout = skin::layout();
    ui.row()
        .w_fill()
        .px(layout.gutter)
        .py(layout.medium)
        .gap(layout.small)
        .items_center()
        .children(|ui| {
            if let Some((text, at)) =
                notice.filter(|(_, at)| at.elapsed() < Duration::from_millis(2200))
            {
                let _ = at;
                ui.text(text).text_size(px("fs-desc")).muted().truncate();
                ui.request_repaint();
            }
            ui.spacer();
            if ui
                .button("复制主题")
                .icon(IconName::Copy)
                .outline()
                .small()
                .clicked()
            {
                if let Ok(text) = serde_json::to_string_pretty(config) {
                    ui.copy_text(text);
                    *notice = Some(("已复制主题 JSON", Instant::now()));
                }
            }
            if ui
                .button("从剪贴板导入")
                .icon(IconName::Download)
                .outline()
                .small()
                .clicked()
            {
                let parsed = ui
                    .clipboard_text()
                    .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                    .filter(Value::is_object);
                let message = if let Some(value) = parsed {
                    *config = Customization::from_value(&value);
                    "已从剪贴板导入主题"
                } else {
                    "剪贴板中不是有效的主题 JSON"
                };
                *notice = Some((message, Instant::now()));
            }
            if config != &Customization::default()
                && ui
                    .button("恢复默认")
                    .icon(IconName::Undo)
                    .outline()
                    .small()
                    .clicked()
            {
                *config = Customization::default();
                *notice = Some(("已恢复默认外观", Instant::now()));
            }
        });
}
