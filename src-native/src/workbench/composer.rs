use super::{Workbench, service::Action};
use crate::{protocol::Model, skin};
use cpui::{IconName, Ui};

pub(super) fn composer_box(
    state: &mut Workbench,
    ui: &mut Ui<'_>,
    model: Option<&Model>,
    busy: bool,
    placeholder: &str,
) -> Option<Action> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut action = None;
    let can_send =
        !busy && state.service.is_some() && model.is_some() && !state.draft.trim().is_empty();
    ui.column().w_fill().pb(layout.gutter).children(|ui| {
        ui.column()
            .w_fill()
            .pt(12.0)
            .px(layout.medium)
            .pb(layout.small)
            .gap(layout.tiny)
            .rounded(layout.input)
            .border(1, colors.border)
            .bg(colors.input)
            .shadow_sm()
            .children(|ui| {
                let submitted = ui
                    .textarea(&mut state.draft)
                    .multiline(2)
                    .bare()
                    .submit_on_enter(true)
                    .placeholder(placeholder)
                    .w_fill()
                    .submitted();
                if submitted && can_send {
                    if let Some(m) = model {
                        action = Some(state.send(m));
                    }
                }
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(layout.small)
                    .children(|ui| {
                        if let Some(target) = state.target {
                            if ui
                                .button(format!("跟进工单 #{target} ×"))
                                .outline()
                                .small()
                                .clicked()
                            {
                                state.target = None;
                            }
                        }
                        if let Some(m) = model {
                            ui.text(m.display_name()).text_sm().muted();
                        } else {
                            ui.text("请先在开发会话中选择模型").text_sm().muted();
                        }
                        ui.spacer();
                        if ui
                            .button("发送")
                            .icon(IconName::ArrowUp)
                            .primary()
                            .small()
                            .disabled(!can_send)
                            .clicked()
                        {
                            if let Some(m) = model {
                                action = Some(state.send(m));
                            }
                        }
                    });
            });
    });
    action
}
