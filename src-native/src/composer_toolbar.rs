use cpui::{CursorIcon, Font, IconName, Key, Rect, Ui, accesskit::Role};

use crate::{chat::Chat, codex_icons, composer_picker, composer_ring, composer_trust, skin};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Primary {
    Send,
    Steer,
    Stop,
    Resume,
}

pub fn toolbar(
    chat: &mut Chat,
    ui: &mut Ui<'_>,
    project_trust: &str,
    width: f32,
    can_send: bool,
    has_text: bool,
    stop_armed: bool,
) -> Option<&'static str> {
    let (layout, colors) = (skin::layout(), skin::palette(ui.theme().is_dark()));
    let (busy, side_chat, compact) = (chat.busy(), chat.is_ephemeral(), width <= 380.0);
    let model_disabled = (!chat.connected && !chat.sleeping && !chat.waking_from_sleep)
        || (chat.cached_open && !chat.waking_from_sleep)
        || chat.models.is_empty();
    let paused = !side_chat && chat.ui.paused && chat.prompt.is_none();
    let action = match (busy, has_text, paused) {
        _ if chat.pending_send.is_some() => Primary::Stop,
        (true, true, _) => Primary::Steer,
        (true, false, _) => Primary::Stop,
        (false, false, true) => Primary::Resume,
        _ => Primary::Send,
    };
    let primary_enabled = match action {
        Primary::Stop => true,
        Primary::Resume => {
            (chat.connected || chat.sleeping || chat.waking_from_sleep)
                && !chat.ui.compacting
                && chat.requests.is_empty()
                && (!chat.loading_history || chat.waking_from_sleep)
        }
        _ => can_send,
    };
    let (mut trust_picked, mut toggle_attach, mut run_primary) = (None, false, false);
    let fixed = if compact { 126.0 } else { 196.0 } + if side_chat { 0.0 } else { 26.0 };
    let model_max = (width - fixed).clamp(64.0, 256.0);
    let btn_sz = if side_chat { 32.0 } else { 30.0 };

    ui.row()
        .w_fill()
        .px(layout.small)
        .pb(layout.small)
        .gap(layout.tiny)
        .items_center()
        .children(|ui| {
            let open = chat.attach_open;
            let (_, attach) = ui
                .row()
                .size(btn_sz, btn_sz)
                .center()
                .rounded(16.0)
                .when(open, |c| c.bg(colors.hover))
                .hover(|s| s.bg(colors.hover))
                .children_with_response(|ui| {
                    let fg = if open {
                        colors.primary
                    } else {
                        colors.secondary
                    };
                    ui.icon(IconName::Plus).size(18).text_color(fg).passive();
                });
            if attach.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
            toggle_attach = attach.clicked();
            trust_picked = composer_trust::picker(ui, project_trust, compact);
            ui.spacer();
            ui.row().gap(layout.tiny).items_center().children(|ui| {
                if !side_chat {
                    composer_ring::context_ring(chat, ui);
                }
                composer_picker::model_picker(chat, ui, model_disabled, model_max);
                run_primary = action_button(ui, action, stop_armed, primary_enabled);
            });
        });

    if toggle_attach {
        chat.attach_open = !chat.attach_open;
        if chat.attach_open {
            chat.attach_query.clear();
        }
    }
    if run_primary {
        chat.attach_open = false;
        match action {
            Primary::Stop => (chat.stop_armed_at = None, chat.cancel()).1,
            Primary::Resume => chat.resume(),
            Primary::Steer => {
                chat.ui.send_flight.arm_from_recorded();
                chat.steer("steer");
            }
            Primary::Send => {
                chat.ui.send_flight.arm_from_recorded();
                chat.submit();
            }
        }
    }
    trust_picked
}

fn action_button(ui: &mut Ui<'_>, action: Primary, stop_armed: bool, enabled: bool) -> bool {
    let label = match action {
        Primary::Stop => "暂停",
        Primary::Resume => "继续",
        Primary::Steer => "引导",
        Primary::Send => "发送",
    };
    let (size, colors) = (32.0, skin::palette(ui.theme().is_dark()));
    let (primary, icon_fg) = (colors.composer_primary, colors.composer_primary_text);
    let response = ui.column().disabled(!enabled).children(|ui| {
        ui.canvas(size, size)
            .rounded(16.0)
            .keys(&[Key::Enter, Key::Space])
            .aria_role(Role::Button)
            .aria_label(label)
            .paint(move |p| {
                let a = if !enabled {
                    0.5
                } else if p.response().hovered() {
                    0.85
                } else {
                    1.0
                };
                p.rounded(Rect::new(0.0, 0.0, size, size), 16.0, primary.alpha(a));
                match action {
                    Primary::Stop if stop_armed => {
                        let f = Font::ui(11.0).bold();
                        p.text(f, ((size - p.measure(f, "Esc")) * 0.5, 9.5), "Esc", icon_fg);
                    }
                    Primary::Stop => codex_icons::stop_square(p, 7.0, 7.0, 18.0, icon_fg),
                    Primary::Resume => codex_icons::play_triangle(p, 7.0, 7.0, 18.0, icon_fg),
                    _ => codex_icons::arrow_up(p, 7.0, 7.0, 18.0, icon_fg),
                }
            })
    });
    if enabled && response.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    enabled
        && (response.clicked()
            || ui.key_pressed_on(&response, Key::Enter)
            || ui.key_pressed_on(&response, Key::Space))
}
