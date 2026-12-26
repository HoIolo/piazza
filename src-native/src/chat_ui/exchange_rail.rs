#[cfg(test)]
use cpui::Place;
use cpui::{CursorIcon, Rect, Ui};

use super::{exchange::Exchange, exchange_rail_preview, state::UiState};
use crate::{skin, skin_tokens::fast_motion_factor};

const BASE_W: f32 = 10.0;
const GROW_W: f32 = 14.0;
const RADIUS: f32 = 4.0;
const MAX_TICKS: usize = 48;
const SLOT_H: f32 = 11.0;
const MIN_WIDTH: f32 = 860.0;

pub struct RailState {
    ticks: Vec<usize>,
    x: f32,
    y: f32,
    tick_hover: Option<usize>,
    jump: Option<usize>,
    active: bool,
}

fn prepare_rail(
    state: &mut UiState,
    exchanges: &[Exchange],
    stage_rect: Rect,
    active_index: usize,
) -> Option<(Vec<usize>, usize, f32, f32)> {
    if exchanges.len() < 2 || stage_rect.w < MIN_WIDTH || stage_rect.h < 120.0 {
        state.rail_hover = None;
        state.rail_preview = None;
        state.rail_preview_rect = None;
        return None;
    }
    let layout = skin::layout();
    let capacity = ((stage_rect.h - 2.0 * layout.small) / SLOT_H) as usize;
    let count = exchanges.len().min(capacity).min(MAX_TICKS);
    let last = exchanges.len() - 1;
    let ticks: Vec<usize> = (0..count)
        .map(|k| (k * last + (count - 1) / 2) / (count - 1))
        .collect();
    let active_tick = ticks
        .iter()
        .enumerate()
        .min_by_key(|(_, idx)| idx.abs_diff(active_index))
        .map(|(k, _)| k)
        .unwrap_or(0);
    let total_h = ticks.len() as f32 * SLOT_H + 2.0 * layout.small;
    let x = stage_rect.x + layout.gutter + layout.tiny;
    let y = stage_rect.y + (stage_rect.h - total_h).max(0.0) * 0.5;
    Some((ticks, active_tick, x, y))
}

fn render_tick_rows(
    ui: &mut Ui<'_>,
    ticks: &[usize],
    prev_hover: Option<usize>,
    active_tick: usize,
) -> (Option<usize>, Option<usize>) {
    let colors = skin::palette(ui.theme().is_dark());
    let mut jump = None;
    let mut tick_hover = None;
    for (k, &ex_idx) in ticks.iter().enumerate() {
        let scale = prev_hover.map_or(0.0, |h| (1.0 - k.abs_diff(h) as f32 / RADIUS).max(0.0));
        let tick_w = BASE_W + ui.animate(("rail-width", k), scale) * GROW_W;
        let emphasis = ui.animate(
            ("rail-highlight", k),
            f32::from(k == prev_hover.unwrap_or(active_tick)),
        );
        let tick_h = 2.0 + emphasis;
        let tick_color = colors.border_strong.mix(colors.primary, emphasis);
        let (_, slot) = ui
            .row()
            .w(36.0)
            .h(SLOT_H)
            .items_center()
            .children_with_response(|ui| {
                ui.canvas(36.0, SLOT_H).passive().paint(move |p| {
                    p.rounded(
                        Rect::new(0.0, (SLOT_H - tick_h) * 0.5, tick_w, tick_h),
                        1.0,
                        tick_color,
                    );
                });
            });
        if slot.hovered() {
            ui.set_cursor(CursorIcon::Pointer);
            tick_hover = Some(k);
        }
        if slot.clicked() {
            jump = Some(ex_idx);
        }
    }
    (tick_hover, jump)
}

/// Renders the left-edge conversation tick rail inside Layer-0 `ui.stack()` so floating popovers
/// opened from topbar or sidebar always paint cleanly above the rail.
pub fn render_ticks_in_stack(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    exchanges: &[Exchange],
    stage_rect: Rect,
    active_index: usize,
) -> RailState {
    let Some((ticks, active_tick, x, y)) = prepare_rail(state, exchanges, stage_rect, active_index)
    else {
        return RailState {
            ticks: Vec::new(),
            x: 0.0,
            y: 0.0,
            tick_hover: None,
            jump: None,
            active: false,
        };
    };
    let layout = skin::layout();
    let prev_hover = state.rail_hover;
    // Tick count uses the previous frame's scroll rect. Keep those rows
    // from imposing that height on the stack while the viewport shrinks.
    let (tick_hover, jump) = ui
        .column()
        .h_fill()
        .overflow_hidden()
        .justify_center()
        .justify_self_start()
        .pl(layout.gutter + layout.tiny)
        .py(layout.small)
        .children(|ui| render_tick_rows(ui, &ticks, prev_hover, active_tick));
    RailState {
        ticks,
        x,
        y,
        tick_hover,
        jump,
        active: true,
    }
}

/// Renders the hover preview popover outside the timeline stack and returns any clicked jump target.
pub fn render_preview(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    exchanges: &[Exchange],
    stage_rect: Rect,
    rail: RailState,
) -> Option<usize> {
    if !rail.active {
        return None;
    }
    let layout = skin::layout();
    let prev_hover = state.rail_hover;
    let last_card = state.rail_preview_rect;
    let mut jump = rail.jump;
    let keep_hover = prev_hover.filter(|&k| {
        let tick_y = rail.y + layout.small + k as f32 * SLOT_H;
        pointer_in_preview(ui.pointer(), last_card, rail.x, tick_y)
    });
    let next_hover = rail.tick_hover.or(keep_hover);
    state.rail_hover = next_hover;
    state.rail_preview = next_hover.or(state.rail_preview);
    let alpha = ui.animate_slower(
        "rail-preview",
        f32::from(next_hover.is_some()),
        fast_motion_factor(),
    );
    let mut next_card = None;
    if alpha > 0.0
        && let Some(k) = state.rail_preview
        && let Some(&ex_idx) = rail.ticks.get(k)
    {
        let hit = exchange_rail_preview::render(
            ui,
            &exchanges[ex_idx],
            stage_rect,
            (rail.x + 48.0, rail.y + layout.small + k as f32 * SLOT_H),
            alpha,
            next_hover.is_some(),
        );
        next_card = Some(hit.rect);
        if hit.clicked {
            jump = Some(ex_idx);
        }
    }
    state.rail_preview_rect = next_card;
    jump
}

/// Standalone overlay rail helper retained for isolated rail unit tests.
#[cfg(test)]
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    exchanges: &[Exchange],
    stage_rect: Rect,
    active_index: usize,
) -> Option<usize> {
    let Some((ticks, active_tick, x, y)) = prepare_rail(state, exchanges, stage_rect, active_index)
    else {
        return None;
    };
    let layout = skin::layout();
    let prev_hover = state.rail_hover;
    let (tick_hover, jump) = ui
        .overlay(Place::Exact(x, y))
        .py(layout.small)
        .children(|ui| render_tick_rows(ui, &ticks, prev_hover, active_tick));
    render_preview(
        ui,
        state,
        exchanges,
        stage_rect,
        RailState {
            ticks,
            x,
            y,
            tick_hover,
            jump,
            active: true,
        },
    )
}

fn pointer_in_preview(
    ptr: Option<(f32, f32)>,
    card: Option<Rect>,
    rail_x: f32,
    tick_y: f32,
) -> bool {
    let (Some((px, py)), Some(card)) = (ptr, card) else {
        return false;
    };
    if px >= card.x && px <= card.right() && py >= card.y && py <= card.bottom() {
        return true;
    }
    let bridge_top = card.y.min(tick_y);
    let bridge_bottom = card.bottom().max(tick_y + SLOT_H);
    px >= rail_x + 32.0 && px <= card.x && py >= bridge_top && py <= bridge_bottom
}
