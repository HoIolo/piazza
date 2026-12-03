use cpui::{CursorIcon, Response, Ui};

use super::{FOCUS_RING_W, FieldChrome};

/// Unified multiline textarea with comfortable padding, crisp border, and soft focus halo.
pub struct TextAreaField<'u, 'a, 'v> {
    ui: &'u mut Ui<'a>,
    value: &'v mut String,
    placeholder: &'v str,
    rows: u32,
    autofocus: bool,
    disabled: bool,
}

pub fn textarea<'u, 'a, 'v>(
    ui: &'u mut Ui<'a>,
    value: &'v mut String,
) -> TextAreaField<'u, 'a, 'v> {
    TextAreaField {
        ui,
        value,
        placeholder: "",
        rows: 4,
        autofocus: false,
        disabled: false,
    }
}

impl<'v> TextAreaField<'_, '_, 'v> {
    pub fn placeholder(mut self, text: &'v str) -> Self {
        self.placeholder = text;
        self
    }
    pub fn rows(mut self, rows: u32) -> Self {
        self.rows = rows.max(1);
        self
    }
    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }
    #[allow(dead_code)]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn show(self) -> Response {
        let dark = self.ui.theme().is_dark();
        let chrome = FieldChrome::for_theme(dark);
        let bg = if self.disabled {
            chrome.bg_disabled
        } else {
            chrome.bg
        };
        let (resp, shell) = self
            .ui
            .column()
            .w_fill()
            .px(12.0)
            .py(10.0)
            .rounded(chrome.radius)
            .bg(bg)
            .border(1, chrome.border)
            .disabled(self.disabled)
            .when(!self.disabled, |c| {
                c.hover(|s| s.border(1, chrome.border_hover))
                    .focus_within(|s| {
                        s.bg(chrome.bg_focus)
                            .border(1, chrome.border_focus)
                            .ring(FOCUS_RING_W, chrome.ring)
                    })
            })
            .children_with_response(|ui| {
                let mut ta = ui.textarea(self.value).multiline(self.rows).bare().w_fill();
                if !self.placeholder.is_empty() {
                    ta = ta.placeholder(self.placeholder);
                }
                if self.autofocus && !self.disabled {
                    ta = ta.autofocus();
                }
                ta.response()
            });
        if !self.disabled && shell.clicked() && !resp.focused() {
            self.ui.focus(&resp);
        }
        if !self.disabled && shell.hovered() {
            self.ui.set_cursor(CursorIcon::Text);
        }
        resp
    }
}
