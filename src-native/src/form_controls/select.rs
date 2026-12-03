use std::fmt::Display;

use cpui::{Align, Ui};

use super::{
    FieldChrome, HEIGHT_COMPACT, HEIGHT_DEFAULT,
    select_menu::{render_popover, trigger_button},
};

/// Unified Piazza dropdown select matching `TextField` geometry, border, and popover menu styling.
pub struct SelectField<'u, 'a, 'v, V, T> {
    ui: &'u mut Ui<'a>,
    value: &'v mut V,
    options: &'v [(V, T)],
    full_width: bool,
    compact: bool,
    width: Option<f32>,
    align: Option<Align>,
    disabled: bool,
    placeholder: &'v str,
}

pub fn select<'u, 'a, 'v, V: PartialEq + Clone, T: Display>(
    ui: &'u mut Ui<'a>,
    value: &'v mut V,
    options: &'v [(V, T)],
) -> SelectField<'u, 'a, 'v, V, T> {
    SelectField {
        ui,
        value,
        options,
        full_width: false,
        compact: false,
        width: None,
        align: None,
        disabled: false,
        placeholder: "",
    }
}

impl<'v, V: PartialEq + Clone, T: Display> SelectField<'_, '_, 'v, V, T> {
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }
    #[allow(dead_code)]
    pub fn w(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    #[allow(dead_code)]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn show(self) -> bool {
        let chrome = FieldChrome::for_theme(self.ui.theme().is_dark());
        let h = if self.compact {
            HEIGHT_COMPACT
        } else {
            HEIGHT_DEFAULT
        };
        let current = self.options.iter().position(|(v, _)| v == self.value);
        let shown = current
            .map(|i| self.options[i].1.to_string())
            .unwrap_or_else(|| self.placeholder.to_owned());
        let fixed_or_full = self.full_width || self.width.is_some();
        let wrap = match (self.width, self.full_width) {
            (Some(w), _) => self.ui.column().w(w),
            (None, true) => self.ui.column().w_fill(),
            (None, false) => self.ui.column(),
        };
        let mut changed = false;
        wrap.children(|ui| {
            let was_open = !self.disabled && ui.local("fc-select-open", || false);
            let trigger = trigger_button(
                ui,
                &shown,
                current.is_none(),
                h,
                fixed_or_full,
                self.disabled,
                was_open,
                chrome,
            );
            if self.disabled {
                return;
            }
            let align = self.align.unwrap_or(if self.full_width {
                Align::Start
            } else {
                Align::End
            });
            let (open_now, picked) = render_popover(ui, &trigger, self.options, current, align);
            ui.local_mut("fc-select-open", || false, |o| *o = open_now);
            if let Some(idx) = picked {
                changed = current != Some(idx);
                *self.value = self.options[idx].0.clone();
            }
        });
        changed
    }
}
