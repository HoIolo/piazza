use crate::sidebar_icons::{Glyph, actions as icons};
use cpui::{CursorIcon, Response, Sizing, Ui};

use super::{
    FOCUS_RING_W, FieldChrome, HEIGHT_COMPACT, HEIGHT_DEFAULT,
    text_actions::{TextOpts, bare_input, trailing_buttons},
};
use crate::skin;

/// Unified single-line text input with Piazza surface, crisp border, and soft focus halo.
pub struct TextField<'u, 'a, 'v> {
    ui: &'u mut Ui<'a>,
    value: &'v mut String,
    width: Sizing,
    opts: TextOpts<'v>,
}

pub fn text_input<'u, 'a, 'v>(ui: &'u mut Ui<'a>, value: &'v mut String) -> TextField<'u, 'a, 'v> {
    TextField {
        ui,
        value,
        width: Sizing::FILL,
        opts: TextOpts::default(),
    }
}

pub fn search_input<'u, 'a, 'v>(
    ui: &'u mut Ui<'a>,
    value: &'v mut String,
    placeholder: &'v str,
) -> TextField<'u, 'a, 'v> {
    text_input(ui, value)
        .placeholder(placeholder)
        .icon(icons::SEARCH)
        .clearable()
        .compact()
}

impl<'v> TextField<'_, '_, 'v> {
    pub fn placeholder(mut self, text: &'v str) -> Self {
        self.opts.placeholder = text;
        self
    }
    pub fn w(mut self, width: impl Into<Sizing>) -> Self {
        self.width = width.into();
        self
    }
    pub fn compact(mut self) -> Self {
        self.opts.compact = true;
        self
    }
    pub fn autofocus(mut self) -> Self {
        self.opts.autofocus = true;
        self
    }
    pub fn password(mut self) -> Self {
        self.opts.password = true;
        self
    }
    pub fn revealable(mut self) -> Self {
        self.opts.revealable = true;
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.opts.disabled = disabled;
        self
    }
    pub fn icon(mut self, icon: Glyph) -> Self {
        self.opts.icon = Some(icon);
        self
    }
    pub fn clearable(mut self) -> Self {
        self.opts.clearable = true;
        self
    }

    pub fn show(self) -> Response {
        let dark = self.ui.theme().is_dark();
        let (colors, chrome) = (skin::palette(dark), FieldChrome::for_theme(dark));
        let o = &self.opts;
        let (h, px_pad) = if o.compact {
            (HEIGHT_COMPACT, 10.0)
        } else {
            (HEIGHT_DEFAULT, 12.0)
        };
        let show_reveal = o.password && o.revealable && !o.disabled;
        let bg = if o.disabled {
            chrome.bg_disabled
        } else {
            chrome.bg
        };

        let ((resp, trailing), shell) = self
            .ui
            .row()
            .w(self.width)
            .h(h)
            .px(px_pad)
            .gap(8.0)
            .items_center()
            .rounded(chrome.radius)
            .bg(bg)
            .border(1, chrome.border)
            .disabled(o.disabled)
            .when(!o.disabled, |r| {
                r.hover(|s| s.border(1, chrome.border_hover))
                    .focus_within(|s| {
                        s.bg(chrome.bg_focus)
                            .border(1, chrome.border_focus)
                            .ring(FOCUS_RING_W, chrome.ring)
                    })
            })
            .children_with_response(|ui| {
                let revealed = show_reveal && ui.local("fc-pwd-reveal", || false);
                if let Some(icon) = o.icon {
                    icon.show(ui, colors.tertiary);
                }
                let resp = bare_input(ui, self.value, o, revealed);
                let trailing = trailing_buttons(
                    ui,
                    o.clearable && !o.disabled,
                    !self.value.is_empty(),
                    show_reveal,
                    revealed,
                    colors.tertiary,
                );
                (resp, trailing)
            });

        if trailing.cleared {
            self.value.clear();
            self.ui.focus(&resp);
        } else if trailing.toggled
            || (!o.disabled && shell.clicked() && !trailing.hovered && !resp.focused())
        {
            self.ui.focus(&resp);
        }
        if !o.disabled && shell.hovered() && !trailing.hovered {
            self.ui.set_cursor(CursorIcon::Text);
        }
        resp
    }
}
