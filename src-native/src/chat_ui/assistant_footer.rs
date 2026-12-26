use cpui::{Align, Color, CursorIcon, IconName, Place, Rect, Side, Ui};

use super::{
    exchange_tools::effective_segments,
    format::format_timestamp,
    motion,
    state::UiState,
    token_metrics::{TurnTokenSummary, format_tps, format_ttft},
    types::Message,
};
use crate::{composer_ring::compact_tokens, skin, skin_tokens::motion_factor};

fn plain_text(msg: &Message) -> String {
    let segs = effective_segments(msg);
    let joined: String = segs
        .iter()
        .filter(|s| s.kind == "text")
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    if joined.trim().is_empty()
        && msg.text.trim().is_empty()
        && let Some(reason) = &msg.error_message
    {
        reason.clone()
    } else if joined.is_empty() {
        msg.text.clone()
    } else {
        joined
    }
}

/// Exact React `AssistantMessage` footer: Copy (`1.6s` Check), GitBranch (`从此分支`),
/// compact per-turn token/speed readout with rich hover breakdown, and hover timestamp.
pub fn render(
    ui: &mut Ui<'_>,
    state: &mut UiState,
    msg: &Message,
    msg_key: &str,
    forkable: bool,
    time_opacity: f32,
    turn_metrics: Option<&TurnTokenSummary>,
) -> bool {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let copy_key = format!("acopy:{msg_key}");
    let copied = state.is_copied(&copy_key);
    let mut forked = false;
    ui.row()
        .w_fill()
        .gap(2.0)
        .offset(-4.0, 0.0)
        .items_center()
        .children(|ui| {
            let icon = if copied {
                IconName::Check
            } else {
                IconName::Copy
            };
            if footer_btn(ui, icon, true) {
                ui.copy_text(plain_text(msg));
                state.mark_copied(copy_key);
            }
            if footer_btn(ui, IconName::GitBranch, forkable) {
                forked = true;
            }
            if let Some(metrics) = turn_metrics {
                render_metrics_chip(ui, msg_key, metrics, dark);
            }
            if let Some(ts) = msg.timestamp.filter(|&t| t > 0)
                && time_opacity > 0.02
            {
                ui.row().pl(6.0).opacity(time_opacity).children(|ui| {
                    ui.text(format_timestamp(ts))
                        .text_size(12.0)
                        .text_color(colors.tertiary);
                });
            }
        });
    forked
}

fn render_metrics_chip(
    ui: &mut Ui<'_>,
    msg_key: &str,
    metrics: &TurnTokenSummary,
    dark: bool,
) {
    let colors = skin::palette(dark);
    let label = metrics.compact_label();
    let chip = ui.row().pl(4.0).children(|ui| {
        let (_, chip) = ui
            .row()
            .px(6.0)
            .py(3.0)
            .rounded(6.0)
            .items_center()
            .hover(|s| s.bg(colors.hover))
            .children_with_response(|ui| {
                ui.text(&label)
                    .mono()
                    .text_size(11.5)
                    .text_color(colors.tertiary)
                    .no_shrink();
            });
        chip
    });
    let shown = ui.animate_curve(
        ("footer-tok-tip", msg_key),
        f32::from(chip.hovered()),
        motion_factor("dur-fast"),
        motion::ease,
    );
    if shown > 0.01 {
        let anchor = chip.rect();
        let place = Place::Anchored {
            anchor: Rect::new(anchor.x, anchor.y - 4.0, anchor.w, anchor.h),
            side: Side::Top,
            align: Align::Start,
        };
        let ink = Color::hex(0xffffff);
        ui.passive_overlay(place)
            .px(12.0)
            .py(9.0)
            .gap(4.0)
            .rounded(12.0)
            .border(1, ink.alpha(0.12))
            .bg(Color::hex(if dark { 0x262626 } else { 0x1a1a1a }))
            .shadow_md()
            .opacity(shown)
            .offset(0.0, (1.0 - shown) * 4.0)
            .children(|ui| {
                if let Some(tps) = metrics.tps() {
                    tip_row(ui, "输出速度", &format_tps(tps), ink);
                }
                if let Some(ttft) = metrics.ttft_ms {
                    tip_row(ui, "首字延迟", &format_ttft(ttft), ink);
                }
                if metrics.input > 0 {
                    let val = match metrics.cache_hit_percent() {
                        Some(pct) => format!("{}（缓存 {pct}%）", compact_tokens(metrics.input)),
                        None => compact_tokens(metrics.input),
                    };
                    tip_row(ui, "输入", &val, ink);
                }
                if metrics.output > 0 {
                    let val = if metrics.reasoning > 0 {
                        format!(
                            "{}（含推理 {}）",
                            compact_tokens(metrics.output),
                            compact_tokens(metrics.reasoning)
                        )
                    } else {
                        compact_tokens(metrics.output)
                    };
                    tip_row(ui, "输出", &val, ink);
                }
            });
    }
}

fn tip_row(ui: &mut Ui<'_>, key: &str, value: &str, ink: Color) {
    ui.row().w_fill().gap(14.0).items_center().children(|ui| {
        ui.text(key)
            .text_size(11.5)
            .text_color(ink.alpha(0.68))
            .no_shrink();
        ui.spacer();
        ui.text(value)
            .mono()
            .text_size(11.5)
            .font_medium()
            .text_color(ink.alpha(0.95))
            .no_shrink();
    });
}

fn footer_btn(ui: &mut Ui<'_>, icon: IconName, enabled: bool) -> bool {
    let colors = skin::palette(ui.theme().is_dark());
    let (_, resp) = ui
        .row()
        .size(26.0, 26.0)
        .center()
        .rounded(6.0)
        .when(enabled, |c| c.hover(|s| s.bg(colors.hover)))
        .children_with_response(|ui| {
            let fg = if enabled {
                colors.tertiary
            } else {
                colors.tertiary.alpha(0.4)
            };
            ui.icon(icon).size(14).text_color(fg).passive();
        });
    if enabled && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    enabled && resp.clicked()
}
