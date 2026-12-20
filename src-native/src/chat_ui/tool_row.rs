use std::f32::consts::FRAC_PI_2;

use cpui::{Color, CursorIcon, Font, IconName, Ui};

use super::{
    motion::{ease, hash_str, sweep_window},
    state::UiState,
    status_line::rotating_chevron,
    tool_icons::render_tool_icon,
};
use crate::{
    skin,
    skin_tokens::{fast_motion_factor, px},
};

pub struct Activity<'a> {
    pub key: &'a str,
    pub icon: Option<&'a str>,
    pub title: &'a str,
    pub arg: &'a str,
    pub error_icon: bool,
    pub running: bool,
    pub open: bool,
}

pub fn render(ui: &mut Ui<'_>, state: &mut UiState, item: Activity<'_>) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let width = ui.available_width();
    let fast = fast_motion_factor();
    let hovered = state.is_hovered(item.key);
    let hover = ui.animate_curve(("activity-hover", item.key), f32::from(hovered), fast, ease);
    let chevron = ui.animate_curve(
        ("activity-chevron", item.key),
        f32::from(hovered || item.open),
        fast,
        ease,
    );
    let rotation = ui.animate_curve(
        ("activity-rotation", item.key),
        f32::from(item.open),
        1.0,
        ease,
    );
    let icon_fg = colors.tertiary.mix(colors.primary, hover);
    let label = if item.arg.is_empty() {
        item.title.into()
    } else {
        format!("{} {}", item.title, item.arg)
    };
    let (_, head) = ui
        .row()
        .max_w(width)
        .gap(px("activity-icon-gap"))
        .min_h(px("activity-line-height"))
        .items_center()
        .rounded(px("r-item"))
        .as_button(label, Some(item.open))
        .children_with_response(|ui| {
            if let Some(name) = item.icon {
                render_tool_icon(ui, name, 16.0, icon_fg);
            }
            activity_label(ui, &item, colors.activity.mix(colors.primary, hover), width);
            if chevron > 0.0 {
                ui.row().w(12.0).opacity(chevron).children(|ui| {
                    rotating_chevron(ui, 12.0, rotation * FRAC_PI_2, icon_fg);
                });
            }
            if item.error_icon {
                ui.icon(IconName::Alert)
                    .size(13)
                    .text_color(colors.diff_del)
                    .passive();
            }
        });
    if head.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    if head.hovered() || head.focus_ring() > 0.0 {
        state.next_hovered.insert(item.key.into());
    }
    head.clicked()
}

fn activity_label(ui: &mut Ui<'_>, item: &Activity<'_>, rest: Color, available: f32) {
    let body = px("fs-body");
    let desc = px("fs-desc");
    let prefix = if item.arg.is_empty() {
        item.title.into()
    } else {
        format!("{} ", item.title)
    };
    let before_arg = ui.text_width(Font::ui(body), &prefix);
    let width = (before_arg + ui.text_width(Font::mono(desc), item.arg)).min(available);
    let sweep = activity_sweep(ui, item.running, width);
    let base = if item.running && ui.theme().motion > 0.0 {
        skin::palette(ui.theme().is_dark()).tertiary
    } else {
        rest
    };
    let enter = if item.running {
        let key = hash_str(&format!("{}|{}", item.title, item.arg));
        ui.animate_from(("tool-refresh", item.key, key), 0.0, 1.0, 0.75)
    } else {
        1.0
    };
    ui.row()
        .max_w(width)
        .items_baseline()
        .gap(0.0)
        .opacity(enter)
        .offset(0.0, 4.0 * (1.0 - enter))
        .children(|ui| {
            {
                let title = ui.text(prefix).text_size(body).text_color(base);
                let title = if item.arg.is_empty() {
                    title.truncate()
                } else {
                    title.no_shrink()
                };
                if let Some((center, spread, tint)) = sweep {
                    title.text_sweep(center, spread, tint);
                }
            }
            if !item.arg.is_empty() {
                let arg = ui
                    .text(item.arg)
                    .mono()
                    .text_size(desc)
                    .text_color(base)
                    .truncate();
                if let Some((center, spread, tint)) = sweep {
                    arg.text_sweep(center - before_arg, spread, tint);
                }
            }
        });
}

fn activity_sweep(ui: &mut Ui<'_>, running: bool, width: f32) -> Option<(f32, f32, Color)> {
    if !running {
        return None;
    }
    let (center, spread) = sweep_window(ui, width)?;
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let tint = colors.primary.alpha(if dark { 0.94 } else { 0.96 });
    Some((center, spread, tint))
}
