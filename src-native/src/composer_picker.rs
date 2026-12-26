use cpui::{Align, CursorIcon, IconName, Side, Ui};

use crate::{
    chat::Chat,
    chat_ui::motion::ease_out,
    composer_model_list, composer_slider, skin,
    skin_tokens::motion_factor,
};

const SIMPLE_WIDTH: f32 = 254.0;
const LIST_WIDTH: f32 = 300.0;

pub fn model_picker(chat: &mut Chat, ui: &mut Ui<'_>, disabled: bool, max_w: f32) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let connecting = chat.model.is_none() && (chat.connecting() || chat.loading_history);
    if chat.models.is_empty() && !connecting && !chat.cached_open && !chat.sleeping && !chat.busy()
    {
        ui.button("配置模型")
            .small()
            .ghost()
            .action(crate::settings::Navigation::Models);
        return;
    }
    let restoring = chat.session.is_some() && connecting;
    let (fallback, fg) = if restoring {
        ("正在恢复会话…", colors.tertiary)
    } else if chat.connecting() {
        ("正在启动 Pi…", colors.tertiary)
    } else {
        ("未选择模型", colors.primary)
    };
    let name = chat
        .model
        .as_ref()
        .map_or_else(|| fallback.to_owned(), |m| m.display_name().to_owned());
    let level_tag = composer_slider::thinking_short(&chat.thinking_level);
    let (_, trigger) = ui
        .row()
        .max_w(max_w.clamp(64.0, 256.0))
        .h(28.0)
        .px(layout.small)
        .gap(layout.tiny)
        .rounded(14.0)
        .items_center()
        .hover(|s| s.bg(colors.hover))
        .disabled(disabled)
        .children_with_response(|ui| {
            if connecting {
                ui.spinner().size(12.0);
            }
            ui.row().gap(layout.tiny).items_baseline().children(|ui| {
                ui.text(&name).text_size(13.0).text_color(fg).truncate();
                if let Some(tag) = level_tag {
                    ui.text(tag)
                        .text_size(13.0)
                        .text_color(colors.tertiary)
                        .no_shrink();
                }
            });
            ui.row().offset(0.0, 1.0).children(|ui| {
                ui.icon(IconName::ChevronDown)
                    .size(14)
                    .text_color(colors.tertiary)
                    .passive();
            });
        });
    if !disabled && trigger.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if disabled {
        return;
    }
    let (mut chosen_model, mut chosen_level, mut chosen_ctx) = (None, None, None);
    let mut open_now = false;
    let has_model = chat.model.is_some();
    let current_ctx = chat.current_context_window().unwrap_or_default();
    let show_list = chat.picker_models_view || !has_model;
    let was_open = ui.local("model-picker-open", || false);
    let was_list_open = ui.local("model-list-open", || false);
    // Smoothly interpolate popover width & crossfade when toggling between the thinking/context
    // card and the searchable grouped model list (while closed, drop the animation state so the
    // next open always starts crisp at its target size).
    let list_t = if was_open {
        ui.animate_curve(
            "model-picker-view",
            f32::from(show_list),
            motion_factor("dur-base"),
            ease_out,
        )
    } else {
        f32::from(show_list)
    };
    let pop_w = SIMPLE_WIDTH + (LIST_WIDTH - SIMPLE_WIDTH) * list_t;
    ui.popover(&trigger)
        .side(Side::Top)
        .align(Align::End)
        .w(pop_w)
        .menu_panel(
            colors.popover_bg,
            colors.popover_border,
            layout.palette_radius,
            colors.popover_shadow,
        )
        .children(|ui| {
            open_now = true;
            if has_model {
                ui.reveal_height("model-picker-simple", !show_list, ease_out, |ui| {
                    ui.column()
                        .w_fill()
                        .opacity((1.0 - list_t).clamp(0.0, 1.0))
                        .offset(-8.0 * list_t, 0.0)
                        .disabled(show_list)
                        .children(|ui| {
                            simple_pane(
                                chat,
                                ui,
                                &name,
                                composer_slider::header_tag(
                                    &chat.thinking_levels,
                                    &chat.thinking_level,
                                ),
                                current_ctx,
                                &mut chosen_level,
                                &mut chosen_ctx,
                            );
                        });
                });
            }
            ui.reveal_height("model-picker-list", show_list, ease_out, |ui| {
                ui.column()
                    .w_fill()
                    .opacity(list_t.clamp(0.0, 1.0))
                    .offset(8.0 * (1.0 - list_t), 0.0)
                    .disabled(!show_list)
                    .children(|ui| {
                        composer_model_list::model_list_pane(
                            chat,
                            ui,
                            has_model,
                            show_list,
                            &mut chosen_model,
                        );
                    });
            });
        });
    if !open_now {
        chat.picker_models_view = false;
        chat.picker_query.clear();
        chat.picker_provider = None;
    }
    let list_open_now = open_now && (chat.picker_models_view || !has_model);
    if list_open_now && !was_list_open && chat.connected && chat.has_worker() {
        chat.refresh_models();
    }
    ui.local_mut("model-picker-open", || false, |o| *o = open_now);
    ui.local_mut("model-list-open", || false, |o| *o = list_open_now);
    let _ = chosen_level.as_deref().map(|l| chat.set_thinking_level(l));
    let _ = chosen_ctx.map(|w| chat.set_context_window(w));
    if let Some(model) = chosen_model {
        chat.model_choice = Some(model);
        chat.picker_models_view = false;
        chat.picker_query.clear();
        chat.picker_provider = None;
        chat.change_model();
    }
}

#[allow(clippy::too_many_arguments)]
fn simple_pane(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    name: &str,
    level_tag: Option<&str>,
    current_ctx: u64,
    chosen_level: &mut Option<String>,
    chosen_ctx: &mut Option<u64>,
) {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    ui.column().w_fill().gap(2.0).children(|ui| {
        let (_, row) = ui
            .row()
            .w_fill()
            .h(36.0)
            .px(layout.small)
            .gap(layout.tiny)
            .center()
            .rounded(layout.item_radius)
            .hover(|s| s.bg(colors.hover))
            .children_with_response(|ui| {
                ui.text(name)
                    .text_size(14.0)
                    .font_medium()
                    .text_color(colors.primary)
                    .truncate();
                if let Some(tag) = level_tag {
                    ui.text(tag)
                        .text_size(14.0)
                        .font_medium()
                        .text_color(colors.tertiary);
                }
                ui.icon(IconName::ChevronRight)
                    .size(13)
                    .text_color(colors.tertiary)
                    .passive();
            });
        if row.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        chat.picker_models_view |= row.clicked();
        *chosen_level =
            composer_slider::level_slider(ui, &chat.thinking_levels, &chat.thinking_level);
        *chosen_ctx = composer_slider::context_pills(ui, chat, current_ctx);
    });
}
