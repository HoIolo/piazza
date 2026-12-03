pub mod map;
mod pills;
pub mod presets;

use cpui::{CursorIcon, IconName, Ui};

use self::{
    map::{LEVELS, parse_raw, raw_text, toggle},
    pills::{badge, level_pill, level_summary},
    presets::match_preset,
};
use super::model_draft::ModelDraft;
use crate::{chat_ui::motion::ease, form_controls, skin, skin_tokens::px};

/// Exact React `ThinkingLevelField.tsx`: preset matching, chip summary, collapsible per-level pills + raw map.
pub(super) fn render(ui: &mut Ui<'_>, draft: &mut ModelDraft) {
    let colors = skin::palette(ui.theme().is_dark());
    if !draft.reasoning {
        ui.column().w_fill().gap(4.0).children(|ui| {
            ui.text("思考强度")
                .text_size(px("fs-desc"))
                .font_medium()
                .text_color(colors.secondary);
            ui.text("开启「支持推理」后可配置思考强度档位")
                .text_size(px("fs-desc"))
                .text_color(colors.tertiary);
        });
        return;
    }
    let preset = match_preset(&draft.id);
    let preset_label = preset.as_ref().map(|(l, _)| *l);
    let preset_map = preset.map(|(_, m)| m);
    if !draft.thinking_custom {
        let next_raw = raw_text(preset_map.as_ref());
        if draft.thinking_raw != next_raw {
            draft.thinking_raw = next_raw;
        }
    }
    let effective = if draft.thinking_custom {
        draft.thinking_map.as_ref()
    } else {
        preset_map.as_ref()
    };
    let advanced = draft.thinking_custom || (preset_label.is_none() && !draft.id.trim().is_empty());
    let (mut toggle_custom, mut toggled_level, mut raw_changed) = (false, None, false);

    ui.column().w_fill().gap(8.0).children(|ui| {
        ui.row().w_fill().gap(8.0).items_center().children(|ui| {
            ui.text("思考强度")
                .text_size(px("fs-desc"))
                .font_medium()
                .text_color(colors.secondary);
            if draft.thinking_custom {
                badge(ui, "自定义", colors.blue, colors.blue.alpha(0.12));
            } else if let Some(lbl) = preset_label {
                badge(ui, &format!("已匹配 {lbl}"), colors.tertiary, colors.hover);
            }
        });
        level_summary(ui, effective);
        let toggle_lbl = if draft.thinking_custom {
            "恢复预设"
        } else {
            "高级：逐个档位指定"
        };
        let (_, btn) = ui
            .row()
            .gap(4.0)
            .py(2.0)
            .items_center()
            .as_button(toggle_lbl, None)
            .children_with_response(|ui| {
                let ch = if advanced {
                    IconName::ChevronUp
                } else {
                    IconName::ChevronDown
                };
                ui.icon(ch).size(13).text_color(colors.tertiary).passive();
                ui.text(toggle_lbl)
                    .text_size(px("fs-desc"))
                    .text_color(colors.tertiary);
            });
        if btn.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        toggle_custom = btn.clicked();
        ui.reveal_height("model-thinking-advanced", advanced, ease, |ui| {
            ui.column()
                .w_fill()
                .p(12.0)
                .gap(8.0)
                .rounded(skin::layout().item_radius)
                .border(1, colors.border_subtle)
                .bg(colors.canvas)
                .children(|ui| {
                    ui.text("点击档位切换是否支持；有值的档位会把该字符串发给厂商（如 high）。留空的扩展档视为不支持。")
                        .text_size(11.5)
                        .text_color(colors.tertiary)
                        .w_fill();
                    ui.flow().w_fill().gap(6.0).children(|ui| {
                        for level in LEVELS {
                            if level_pill(ui, level, effective) {
                                toggled_level = Some(level);
                            }
                        }
                    });
                    ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                        ui.text("映射值").text_size(11.5).text_color(colors.tertiary).no_shrink();
                        raw_changed = form_controls::text_input(ui, &mut draft.thinking_raw)
                            .placeholder("留空表示不覆盖")
                            .compact()
                            .show()
                            .changed();
                    });
                });
        });
    });

    if toggle_custom {
        if draft.thinking_custom {
            (draft.thinking_custom, draft.thinking_map) = (false, None);
            draft.thinking_raw = raw_text(preset_map.as_ref());
        } else {
            draft.thinking_custom = true;
            if draft.thinking_map.is_none() {
                draft.thinking_map = preset_map;
            }
            draft.thinking_raw = raw_text(draft.thinking_map.as_ref());
        }
    } else if let Some(lvl) = toggled_level {
        let base = if draft.thinking_custom {
            draft.thinking_map.as_ref()
        } else {
            preset_map.as_ref()
        };
        (draft.thinking_custom, draft.thinking_map) = (true, toggle(lvl, base));
        draft.thinking_raw = raw_text(draft.thinking_map.as_ref());
    } else if raw_changed {
        (draft.thinking_custom, draft.thinking_map) = (true, parse_raw(&draft.thinking_raw));
    }
}
