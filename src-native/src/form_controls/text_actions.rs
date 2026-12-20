use crate::sidebar_icons::{Glyph, actions as icons};
use cpui::{Color, CursorIcon, Response, Ui};

use crate::skin;

#[derive(Default)]
pub(super) struct TextOpts<'v> {
    pub placeholder: &'v str,
    pub compact: bool,
    pub autofocus: bool,
    pub password: bool,
    pub revealable: bool,
    pub disabled: bool,
    pub icon: Option<Glyph>,
    pub clearable: bool,
}

pub(super) struct TrailingState {
    pub hovered: bool,
    pub cleared: bool,
    pub toggled: bool,
}

pub(super) fn bare_input(
    ui: &mut Ui<'_>,
    value: &mut String,
    o: &TextOpts<'_>,
    revealed: bool,
) -> Response {
    let mut input = ui.text_input(value).bare().w_fill();
    if !o.placeholder.is_empty() {
        input = input.placeholder(o.placeholder);
    }
    if o.compact {
        input = input.small();
    }
    if o.autofocus && !o.disabled {
        input = input.autofocus();
    }
    if o.password && !revealed {
        input = input.password();
    }
    input.response()
}

pub(super) fn trailing_buttons(
    ui: &mut Ui<'_>,
    clearable: bool,
    has_value: bool,
    show_reveal: bool,
    revealed: bool,
    fg: Color,
) -> TrailingState {
    let mut state = TrailingState {
        hovered: false,
        cleared: false,
        toggled: false,
    };
    if clearable && has_value {
        let btn = inline_icon_btn(ui, icons::CLOSE, "清空", fg);
        state.hovered |= btn.hovered();
        state.cleared = btn.clicked();
    }
    if show_reveal {
        let (icon, label) = if revealed {
            (icons::EYE_OFF, "隐藏密码")
        } else {
            (icons::EYE, "显示密码")
        };
        let btn = inline_icon_btn(ui, icon, label, fg);
        state.hovered |= btn.hovered();
        if btn.clicked() {
            ui.local_mut("fc-pwd-reveal", || false, |v| *v = !*v);
            state.toggled = true;
        }
    }
    state
}

fn inline_icon_btn(ui: &mut Ui<'_>, icon: Glyph, label: &str, fg: Color) -> Response {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, btn) = ui
        .row()
        .size(20.0, 20.0)
        .center()
        .rounded(4.0)
        .as_button(label, None)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            icon.show(ui, fg);
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    btn
}
