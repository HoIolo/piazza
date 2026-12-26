pub mod map;
mod pills;
pub mod presets;

use cpui::Ui;

use self::{
    map::{LEVELS, parse_raw, raw_text, toggle},
    pills::{badge, level_pill, level_summary},
    presets::match_preset,
};
use super::{model_controls, model_draft::ModelDraft};
use crate::{chat_ui::motion::ease, form_controls, skin, skin_tokens::px};

pub(super) fn render(ui: &mut Ui<'_>, draft: &mut ModelDraft) {
    let colors = skin::palette(ui.theme().is_dark());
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
    let (mut reset, mut toggled_level, mut raw_changed) = (false, None, false);
    let layout = skin::layout();

    ui.column().w_fill().gap(layout.small).children(|ui| {
        ui.row()
            .w_fill()
            .gap(layout.small)
            .items_center()
            .children(|ui| {
                ui.text("思考强度")
                    .text_size(px("fs-body"))
                    .text_color(colors.primary);
                if draft.thinking_custom {
                    badge(ui, "自定义", colors.blue, colors.blue.alpha(0.12));
                    ui.spacer();
                    reset = ui.button("恢复预设").small().ghost().clicked();
                } else if let Some(lbl) = preset_label {
                    badge(ui, &format!("已匹配 {lbl}"), colors.secondary, colors.hover);
                }
            });
        level_summary(ui, effective);
        model_controls::disclosure(ui, "自定义思考档位", &mut draft.thinking_expanded);
        ui.reveal_height(
            "model-thinking-advanced",
            draft.thinking_expanded,
            ease,
            |ui| {
                ui.column()
                    .w_fill()
                    .p(layout.medium)
                    .gap(layout.small)
                    .rounded(skin::layout().item_radius)
                    .border(1, colors.border_subtle)
                    .bg(colors.canvas)
                    .children(|ui| {
                        ui.text("点击档位启用或停用。可用 high=high 指定请求值，null 表示停用。")
                            .text_size(px("fs-code"))
                            .text_color(colors.secondary)
                            .w_fill();
                        ui.flow().w_fill().gap(layout.small).children(|ui| {
                            for level in LEVELS {
                                if level_pill(ui, level, effective) {
                                    toggled_level = Some(level);
                                }
                            }
                        });
                        ui.row()
                            .w_fill()
                            .gap(layout.small)
                            .items_center()
                            .children(|ui| {
                                ui.text("映射值")
                                    .text_size(px("fs-code"))
                                    .text_color(colors.secondary)
                                    .no_shrink();
                                raw_changed =
                                    form_controls::text_input(ui, &mut draft.thinking_raw)
                                        .placeholder("留空表示不覆盖")
                                        .compact()
                                        .show()
                                        .changed();
                            });
                    });
            },
        );
    });

    if reset {
        (draft.thinking_custom, draft.thinking_map) = (false, None);
        draft.thinking_raw = raw_text(preset_map.as_ref());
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
