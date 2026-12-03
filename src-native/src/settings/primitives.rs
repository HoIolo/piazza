use cpui::{Color, CursorIcon, Rect, Sizing, Ui};

use crate::{
    chat_ui::motion::ease,
    skin,
    skin_tokens::{fast_motion_factor, px},
};

pub fn card(ui: &mut Ui<'_>, title: Option<&str>, body: impl FnOnce(&mut Ui<'_>)) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.column()
        .w_fill()
        .gap(layout.medium)
        .pb(px("sp-10"))
        .children(|ui| {
            if let Some(heading) = title {
                ui.text(heading)
                    .text_size(px("fs-section"))
                    .font_medium()
                    .text_color(colors.primary);
            }
            ui.column()
                .w_fill()
                .rounded(layout.card)
                .border(1, colors.border)
                .bg(colors.surface)
                .children(body);
        });
}

pub fn row(ui: &mut Ui<'_>, label: &str, desc: Option<&str>, control: impl FnOnce(&mut Ui<'_>)) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.row()
        .w_fill()
        .px(layout.gutter)
        .py(layout.gutter)
        .gap(layout.gutter)
        .items_center()
        .children(|ui| {
            ui.column().fill().gap(3.0).children(|ui| {
                ui.text(label)
                    .text_size(px("fs-body"))
                    .font_medium()
                    .text_color(colors.primary);
                if let Some(d) = desc {
                    ui.text(d)
                        .text_size(px("fs-desc"))
                        .text_color(colors.secondary)
                        .w_fill();
                }
            });
            control(ui);
        });
}

pub fn toggle_row(ui: &mut Ui<'_>, label: &str, desc: &str, value: &mut bool) -> bool {
    let mut changed = false;
    row(ui, label, Some(desc), |ui| {
        changed = ui.switch(value, "").changed();
    });
    changed
}

pub fn divider(ui: &mut Ui<'_>) {
    let color = skin::palette(ui.theme().is_dark()).border;
    ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
        p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), color);
    });
}

pub fn segmented<'a>(ui: &mut Ui<'_>, items: &[(&'a str, &str)], current: &str) -> Option<&'a str> {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    let mut picked = None;
    ui.row()
        .p(2.0)
        .gap(2.0)
        .rounded(layout.item_radius)
        .bg(colors.hover)
        .children(|ui| {
            for (code, label) in items {
                let active = *code == current;
                let emphasis = ui.animate_curve(
                    ("setting-segment", code),
                    f32::from(active),
                    fast_motion_factor(),
                    ease,
                );
                let (_, btn) = ui
                    .row()
                    .h(26.0)
                    .px(layout.medium)
                    .center()
                    .rounded(layout.tree_radius)
                    .as_button(*label, None)
                    .bg(colors.surface.alpha(emphasis))
                    .children_with_response(|ui| {
                        ui.text(*label)
                            .text_size(px("fs-desc"))
                            .font_medium()
                            .text_color(colors.secondary.mix(colors.primary, emphasis))
                            .no_shrink();
                    });
                if btn.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if btn.clicked() && !active {
                    picked = Some(*code);
                }
            }
        });
    picked
}

pub fn pill(ui: &mut Ui<'_>, text: &str, fg: Color, bg: Color) {
    ui.row()
        .px(8.0)
        .py(2.0)
        .rounded(999.0)
        .bg(bg)
        .children(|ui| {
            ui.text(text).text_size(11.5).text_color(fg).font_medium();
        });
}

pub fn kbd(ui: &mut Ui<'_>, keys: &[&str]) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row().gap(4.0).items_center().children(|ui| {
        for key in keys {
            ui.row()
                .px(7.0)
                .py(2.0)
                .rounded(5.0)
                .border(1, colors.border_strong)
                .bg(colors.code)
                .children(|ui| {
                    ui.text(*key)
                        .mono()
                        .text_size(11.5)
                        .text_color(colors.secondary);
                });
        }
    });
}
