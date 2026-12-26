use cpui::{CursorIcon, IconName, Place, Ui};

use super::{
    form_fields::{self, API_OPTIONS},
    model_draft::{DEFAULT_OUTPUT, ModelDraft},
    primitives, thinking,
};
use crate::{
    chat_ui::motion::ease, form_controls, sidebar_icons::actions as icons, skin, skin_tokens::px,
};

/// Both editors keep their actions in view, even when detailed reasoning options are open.
pub(super) fn editor(
    ui: &mut Ui<'_>,
    id: &str,
    title: &str,
    subtitle: &str,
    error: Option<&str>,
    confirm: &str,
    fields: impl FnOnce(&mut Ui<'_>),
) -> bool {
    let layout = skin::layout();
    let mut drawn = false;
    let result = ui
        .sheet(id)
        .aria_label(title)
        .size(px("settings-model-sheet-w"))
        .children(|ui| {
            drawn = true;
            let close = editor_header(ui, title, subtitle);
            primitives::divider(ui);
            ui.scroll()
                .fill()
                .p(layout.tiny)
                .pr(layout.medium)
                .gap(layout.gutter)
                .children(fields);
            primitives::divider(ui);
            let choice = form_fields::footer(ui, error, confirm);
            if close { Some(false) } else { choice }
        })
        .flatten();
    if result == Some(false) {
        ui.close_dialog(id);
    }
    // CPUI releases its modal hit area at the start of the exit animation.
    // Do not let a second click fall through to the application underneath.
    if drawn && !ui.is_dialog_open(id) {
        ui.overlay(Place::Fill).children(|_| {});
    }
    result == Some(true)
}

fn editor_header(ui: &mut Ui<'_>, title: &str, subtitle: &str) -> bool {
    let layout = skin::layout();
    ui.row()
        .w_fill()
        .gap(layout.medium)
        .items_center()
        .children(|ui| {
            ui.column().fill().gap(layout.tiny).children(|ui| {
                ui.heading(title)
                    .text_size(px("fs-settings-section"))
                    .font_semibold();
                ui.text(subtitle).muted().w_fill().truncate();
            });
            ui.button("关闭抽屉")
                .icon(IconName::Close)
                .icon_only()
                .ghost()
                .clicked()
        })
}

pub(super) fn api_field(ui: &mut Ui<'_>, value: &mut String, inherit: Option<&str>) {
    form_fields::field(ui, "接口协议", None, |ui| {
        let mut options = Vec::from(API_OPTIONS);
        if let Some(label) = inherit {
            options.insert(0, ("", label));
        }
        let mut cur = value.as_str();
        if !options.iter().any(|(id, _)| *id == cur) {
            options.push((cur, cur));
        }
        if form_controls::select(ui, &mut cur, &options)
            .full_width()
            .show()
        {
            *value = cur.to_owned();
        }
    });
}

pub(super) fn disclosure(ui: &mut Ui<'_>, label: &str, open: &mut bool) {
    let (colors, layout) = (skin::palette(ui.theme().is_dark()), skin::layout());
    let (_, button) = ui
        .row()
        .w_fill()
        .h(layout.nav_row)
        .gap(layout.small)
        .items_center()
        .rounded(layout.item_radius)
        .hover(|s| s.bg(colors.hover))
        .as_button(label, None)
        .children_with_response(|ui| {
            let icon = if *open { icons::UP } else { icons::DOWN };
            icon.show(ui, colors.secondary);
            ui.text(label).font_medium().text_size(px("fs-body"));
        });
    if button.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    *open ^= button.clicked();
}

pub(super) fn details(ui: &mut Ui<'_>, draft: &mut ModelDraft) {
    let layout = skin::layout();
    ui.column().w_fill().gap(layout.gutter).children(|ui| {
        form_fields::field(ui, "模型显示名称", None, |ui| {
            form_controls::text_input(ui, &mut draft.name)
                .placeholder("默认显示模型 ID")
                .show();
        });
        form_fields::field(ui, "上下文窗口", None, |ui| {
            let opts = [
                ("128k", "128k"),
                ("200k", "200k"),
                ("500k", "500k"),
                ("1M", "1M"),
                ("custom", "自定义"),
            ];
            if let Some(pick) = primitives::segmented(ui, &opts, &draft.ctx_mode) {
                draft.ctx_mode = pick.to_owned();
            }
            ui.reveal_height("model-context", draft.ctx_mode == "custom", ease, |ui| {
                form_controls::text_input(ui, &mut draft.ctx_custom)
                    .placeholder("输入 token 数，例如 256000")
                    .show();
            });
        });
        form_fields::field(ui, "最大输出 token 数", None, |ui| {
            let placeholder = format!("默认 {DEFAULT_OUTPUT}");
            form_controls::text_input(ui, &mut draft.max_tokens)
                .placeholder(&placeholder)
                .show();
        });
        primitives::divider(ui);
        form_fields::inline_field(ui, "支持图片输入", |ui| {
            ui.switch(&mut draft.has_image, "")
                .aria_label("支持图片输入");
        });
        form_fields::inline_field(ui, "支持推理", |ui| {
            ui.switch(&mut draft.reasoning, "").aria_label("支持推理");
        });
        ui.reveal_height("model-thinking", draft.reasoning, ease, |ui| {
            thinking::render(ui, draft)
        });
        api_field(ui, &mut draft.api, Some("跟随服务商"));
    });
}
