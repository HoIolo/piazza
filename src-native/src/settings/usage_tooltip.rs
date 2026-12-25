use cpui::{Align, Color, Place, Rect, Side, Sizing, Ui};

use super::usage_charts::{category_color, format_pct, format_tokens, model_color};
use crate::{
    skin,
    skin_tokens::px,
    usage::{DailyUsage, TokenCounts},
};

const DAILY_TIP_WIDTH: f32 = 272.0;
const DETAIL_TIP_WIDTH: f32 = 256.0;

/// Floating hover tooltip card for a single day column in the daily trend chart.
/// Uses `passive_overlay` so sweeping across adjacent bars never steals hover.
#[allow(clippy::too_many_arguments)]
pub fn daily_tooltip(
    ui: &mut Ui<'_>,
    anchor: Rect,
    day: &DailyUsage,
    side: Side,
    is_pinned: bool,
    alpha: f32,
    c_input: Color,
    c_cache: Color,
    c_output: Color,
    c_bg: Color,
) {
    if alpha <= 0.01 || anchor.w <= 0.0 || anchor.h <= 0.0 {
        return;
    }
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let syntax = skin::syntax(dark);
    let layout = skin::layout();
    let slide = match side {
        Side::Left => (1.0 - alpha) * 4.0,
        _ => -(1.0 - alpha) * 4.0,
    };
    let place = Place::Anchored {
        anchor,
        side,
        align: Align::Center,
    };

    ui.passive_overlay(place)
        .w(DAILY_TIP_WIDTH)
        .px(12.0)
        .py(10.0)
        .gap(8.0)
        .rounded(layout.card)
        .border(1, colors.popover_border)
        .bg(colors.popover_bg)
        .shadow(24, 8, colors.popover_shadow)
        .opacity(alpha)
        .offset(slide, 0.0)
        .children(|ui| {
            // Header: date + total tokens
            ui.column().w_fill().gap(2.0).children(|ui| {
                ui.row().w_fill().items_center().gap(8.0).children(|ui| {
                    ui.text(&day.date)
                        .text_size(px("fs-desc"))
                        .font_semibold()
                        .text_color(colors.primary)
                        .no_shrink();
                    ui.spacer();
                    ui.text(format_tokens(day.total))
                        .text_size(px("fs-desc"))
                        .font_semibold()
                        .text_color(colors.primary)
                        .no_shrink();
                });
                if day.total == 0 {
                    ui.text("当日无 Token 消耗记录")
                        .text_size(px("fs-code"))
                        .text_color(colors.tertiary);
                } else {
                    let hit = (day.cache_hit_ratio() * 100.0).round() as u32;
                    let sub = if day.cache_read > 0 {
                        format!("{} 次调用 · 缓存命中 {}%", day.calls, hit)
                    } else {
                        format!("{} 次调用", day.calls)
                    };
                    ui.text(sub)
                        .text_size(px("fs-code"))
                        .text_color(colors.tertiary);
                }
            });

            if day.total > 0 {
                thin_divider(ui, colors.border_subtle);
                ui.column().w_fill().gap(5.0).children(|ui| {
                    tip_row(
                        ui,
                        c_input,
                        "输入",
                        format_tokens(day.chat_input),
                        Some(format_pct(day.chat_input, day.total)),
                    );
                    tip_row(
                        ui,
                        c_cache,
                        "缓存读取",
                        format_tokens(day.cache_read),
                        Some(format_pct(day.cache_read, day.total)),
                    );
                    tip_row(
                        ui,
                        c_output,
                        "输出",
                        format_tokens(day.output),
                        Some(format_pct(day.output, day.total)),
                    );
                    if day.cache_write > 0 {
                        tip_row(
                            ui,
                            colors.secondary,
                            "缓存写入",
                            format_tokens(day.cache_write),
                            Some(format_pct(day.cache_write, day.total)),
                        );
                    }
                    if day.reasoning > 0 {
                        tip_row(
                            ui,
                            syntax.attribute,
                            "推理思考",
                            format_tokens(day.reasoning),
                            Some(format_pct(day.reasoning, day.total)),
                        );
                    }
                    if day.background > 0 {
                        tip_row(
                            ui,
                            c_bg,
                            "后台与系统",
                            format_tokens(day.background),
                            Some(format_pct(day.background, day.total)),
                        );
                    }
                });

                if day.by_category.len() > 1 || day.background > 0 {
                    thin_divider(ui, colors.border_subtle);
                    ui.column().w_fill().gap(4.0).children(|ui| {
                        ui.text("按用途明细")
                            .text_size(11.0)
                            .font_medium()
                            .text_color(colors.tertiary);
                        for (cat, counts) in day.by_category.iter().take(4) {
                            tip_row(
                                ui,
                                category_color(*cat, dark),
                                cat.label(),
                                format!("{} · {}次", format_tokens(counts.total), counts.calls),
                                None,
                            );
                        }
                    });
                }

                if !day.by_model.is_empty() {
                    thin_divider(ui, colors.border_subtle);
                    ui.column().w_fill().gap(4.0).children(|ui| {
                        ui.text("使用模型")
                            .text_size(11.0)
                            .font_medium()
                            .text_color(colors.tertiary);
                        for (idx, m) in day.by_model.iter().take(3).enumerate() {
                            tip_row(
                                ui,
                                model_color(idx, dark),
                                &m.model,
                                format_tokens(m.counts.total),
                                Some(format_pct(m.counts.total, day.total)),
                            );
                        }
                        if day.by_model.len() > 3 {
                            ui.text(format!("+ 其余 {} 个模型", day.by_model.len() - 3))
                                .text_size(11.0)
                                .text_color(colors.tertiary);
                        }
                    });
                }
            }

            thin_divider(ui, colors.border_subtle);
            let hint = if is_pinned {
                "已固定 · 再次点击取消固定"
            } else {
                "点击柱子可固定对比"
            };
            ui.text(hint).text_size(11.0).text_color(colors.tertiary);
        });
}

/// Floating hover tooltip card for category segments, category rows, and model rows.
#[allow(clippy::too_many_arguments)]
pub fn counts_tooltip(
    ui: &mut Ui<'_>,
    anchor: Rect,
    title: &str,
    provider: Option<&str>,
    accent: Color,
    counts: &TokenCounts,
    grand_total: u64,
    alpha: f32,
) {
    if alpha <= 0.01 || anchor.w <= 0.0 || anchor.h <= 0.0 {
        return;
    }
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let syntax = skin::syntax(dark);
    let layout = skin::layout();
    let place = Place::Anchored {
        anchor,
        side: Side::Top,
        align: Align::Center,
    };

    ui.passive_overlay(place)
        .w(DETAIL_TIP_WIDTH)
        .px(12.0)
        .py(10.0)
        .gap(7.0)
        .rounded(layout.card)
        .border(1, colors.popover_border)
        .bg(colors.popover_bg)
        .shadow(24, 8, colors.popover_shadow)
        .opacity(alpha)
        .offset(0.0, (1.0 - alpha) * 4.0)
        .children(|ui| {
            ui.column().w_fill().gap(2.0).children(|ui| {
                ui.row().w_fill().items_center().gap(6.0).children(|ui| {
                    dot(ui, accent);
                    ui.text(title)
                        .text_size(px("fs-desc"))
                        .font_semibold()
                        .text_color(colors.primary)
                        .truncate();
                    if let Some(prov) = provider.filter(|p| !p.is_empty()) {
                        ui.text(prov)
                            .text_size(11.0)
                            .text_color(colors.tertiary)
                            .no_shrink();
                    }
                    ui.spacer();
                    ui.text(format_tokens(counts.total))
                        .text_size(px("fs-desc"))
                        .font_semibold()
                        .text_color(colors.primary)
                        .no_shrink();
                });
                let avg = if counts.calls > 0 {
                    counts.total / counts.calls
                } else {
                    0
                };
                ui.text(format!(
                    "占比 {} · {} 次调用 · 均次 {}",
                    format_pct(counts.total, grand_total),
                    counts.calls,
                    format_tokens(avg),
                ))
                .text_size(px("fs-code"))
                .text_color(colors.tertiary);
            });

            thin_divider(ui, colors.border_subtle);
            ui.column().w_fill().gap(5.0).children(|ui| {
                tip_row(
                    ui,
                    colors.blue,
                    "新增输入",
                    format_tokens(counts.input),
                    Some(format_pct(counts.input, counts.total)),
                );
                let cache_note = if counts.cache_read > 0 {
                    let hit = (counts.cache_hit_ratio() * 100.0).round() as u32;
                    Some(format!("命中 {hit}%"))
                } else {
                    Some(format_pct(counts.cache_read, counts.total))
                };
                tip_row(
                    ui,
                    colors.diff_add,
                    "缓存读取",
                    format_tokens(counts.cache_read),
                    cache_note,
                );
                if counts.cache_write > 0 {
                    tip_row(
                        ui,
                        colors.secondary,
                        "缓存写入",
                        format_tokens(counts.cache_write),
                        Some(format_pct(counts.cache_write, counts.total)),
                    );
                }
                tip_row(
                    ui,
                    syntax.variable,
                    "模型输出",
                    format_tokens(counts.output),
                    Some(format_pct(counts.output, counts.total)),
                );
                if counts.reasoning > 0 {
                    tip_row(
                        ui,
                        syntax.attribute,
                        "推理思考",
                        format_tokens(counts.reasoning),
                        Some(format_pct(counts.reasoning, counts.total)),
                    );
                }
            });
        });
}

fn tip_row(ui: &mut Ui<'_>, color: Color, label: &str, value: String, extra: Option<String>) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row().w_fill().items_center().gap(6.0).children(|ui| {
        dot(ui, color);
        ui.text(label)
            .text_size(px("fs-code"))
            .text_color(colors.secondary)
            .truncate();
        ui.spacer();
        ui.text(value)
            .text_size(px("fs-code"))
            .font_medium()
            .text_color(colors.primary)
            .no_shrink();
        if let Some(note) = extra {
            ui.row().w(52.0).justify_end().children(|ui| {
                ui.text(note)
                    .text_size(11.0)
                    .text_color(colors.tertiary)
                    .no_shrink();
            });
        }
    });
}

fn dot(ui: &mut Ui<'_>, color: Color) {
    ui.canvas(7.0, 7.0).passive().paint(move |p| {
        p.rounded(Rect::new(0.0, 0.0, 7.0, 7.0), 3.5, color);
    });
}

fn thin_divider(ui: &mut Ui<'_>, color: Color) {
    ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
        p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), color);
    });
}
