use std::time::{Duration, Instant};

use cpui::{Align, CursorIcon, IconName, Key, Side, Ui};
use serde_json::json;

use crate::{chat::Chat, config, sidebar_menu_ui::group_label, skin};

const TRUST_OPTIONS: [(&str, &str, &str); 3] = [
    ("ask", "每次询问", "打开含本地配置的项目时先询问"),
    ("always", "始终信任", "自动加载项目下的扩展、技能与提示词"),
    ("never", "从不信任", "忽略所有项目本地配置"),
];

pub fn picker(ui: &mut Ui<'_>, current: &str, compact: bool) -> Option<&'static str> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let (label, icon, tint) = match current {
        "always" => ("始终信任", IconName::Alert, colors.orange_access),
        "never" => ("从不信任", IconName::ShieldCheck, colors.secondary),
        _ => ("每次询问", IconName::Shield, colors.secondary),
    };
    let (_, trigger) = ui
        .row()
        .h(28.0)
        .px(if compact { 5.0 } else { layout.small })
        .gap(layout.tiny)
        .rounded(layout.item_radius)
        .items_center()
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.icon(icon).size(15).text_color(tint).passive();
            if !compact {
                ui.text(label).text_size(13.0).text_color(tint).no_shrink();
            }
        });
    if trigger.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let mut picked = None;
    ui.popover(&trigger)
        .side(Side::Top)
        .align(Align::Start)
        .w(260.0)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.palette_radius,
            colors.popover_shadow,
        )
        .children(|ui| {
            group_label(ui, "项目信任");
            for (value, title, desc) in TRUST_OPTIONS {
                let selected = value == current;
                let (_, row) = ui
                    .row()
                    .w_fill()
                    .px(layout.small)
                    .py(6.0)
                    .gap(layout.small)
                    .rounded(layout.row_radius)
                    .items_center()
                    .hover(|s| s.bg(colors.sidebar_hover))
                    .children_with_response(|ui| {
                        ui.column().fill().gap(1.0).children(|ui| {
                            ui.text(title).text_size(14.0).text_color(colors.primary);
                            ui.text(desc)
                                .text_size(13.0)
                                .text_color(colors.tertiary)
                                .w_fill();
                        });
                        if selected {
                            ui.icon(IconName::Check)
                                .size(15)
                                .text_color(colors.primary)
                                .passive();
                        }
                    });
                if row.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if row.clicked() {
                    picked = Some(value);
                    ui.close_popover();
                }
            }
        });
    picked
}

pub fn save(level: &str) {
    if let Ok(path) = config::settings_path() {
        if let Ok(mut settings) = config::read_json(&path) {
            if let Some(obj) = settings.as_object_mut() {
                obj.insert("defaultProjectTrust".into(), json!(level));
                let _ = config::write_json(&path, &settings);
            }
        }
    }
}

pub fn update_stop_arm(chat: &mut Chat, ui: &Ui<'_>, busy: bool) -> bool {
    if !busy {
        chat.stop_armed_at = None;
        return false;
    }
    if chat
        .stop_armed_at
        .is_some_and(|at| at.elapsed() > Duration::from_secs(2))
    {
        chat.stop_armed_at = None;
    }
    if ui.input().keys.contains(&Key::Escape) {
        if chat.stop_armed_at.is_some() {
            chat.stop_armed_at = None;
            chat.cancel();
            return false;
        }
        chat.stop_armed_at = Some(Instant::now());
    }
    chat.stop_armed_at.is_some()
}
