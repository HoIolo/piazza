use cpui::{Color, CursorIcon, Font, Rect, Side, Sizing, Ui};

use super::usage_tooltip;
use crate::{
    chat_ui::{motion::ease_out, state::now_ms},
    skin,
    skin_tokens::{fast_motion_factor, px},
    usage::{DailyUsage, UsageCategory},
};

pub fn format_tokens(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1_000_000_000.0)
    } else if n >= 10_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 10_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else if n >= 1_000 {
        format!("{:.2}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

pub fn format_pct(part: u64, total: u64) -> String {
    if total == 0 || part == 0 {
        return "0%".into();
    }
    let pct = part as f64 * 100.0 / total as f64;
    if pct < 0.1 {
        "<0.1%".into()
    } else if pct >= 99.95 {
        "100%".into()
    } else {
        format!("{pct:.1}%")
    }
}

pub fn category_color(cat: UsageCategory, dark: bool) -> Color {
    let colors = skin::palette(dark);
    let syntax = skin::syntax(dark);
    match cat {
        UsageCategory::Chat => colors.blue,
        UsageCategory::Compaction => colors.diff_add,
        UsageCategory::Orchestration => syntax.keyword,
        UsageCategory::MemoryExtract => syntax.variable,
        UsageCategory::MemoryDream => syntax.literal,
        UsageCategory::Title => syntax.attribute,
        UsageCategory::Evolution => syntax.name,
    }
}

pub fn model_color(index: usize, dark: bool) -> Color {
    let colors = skin::palette(dark);
    let syntax = skin::syntax(dark);
    let palette = [
        colors.blue,
        syntax.variable,
        colors.diff_add,
        syntax.literal,
        syntax.keyword,
        syntax.attribute,
    ];
    palette[index % palette.len()]
}

#[derive(Clone, Copy)]
struct HoverBar {
    index: usize,
    rect: Rect,
}

/// Interactive stacked vertical bar chart showing daily token consumption.
/// Each day column is its own CPUI hit-tested widget so hovering across bars
/// immediately highlights the column, opens a floating detail tooltip beside the bar,
/// and syncs the summary strip below on the same frame.
pub fn daily_chart(ui: &mut Ui<'_>, daily: &[DailyUsage]) {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let syntax = skin::syntax(dark);
    let c_cache = colors.diff_add;
    let c_input = colors.blue;
    let c_output = syntax.variable;
    let c_bg = syntax.literal;

    let pinned = ui
        .local("usage-chart-pin", || None::<usize>)
        .filter(|&i| i < daily.len());
    let peak = daily.iter().map(|d| d.total).max().unwrap_or(0).max(1);
    let count = daily.len().max(1);
    let label_stride = if count > 10 { 2 } else { 1 };

    let chart_h = 186.0;
    let top_pad = 24.0;
    let bottom_pad = 26.0;
    let plot_h = chart_h - top_pad - bottom_pad;

    ui.column().w_fill().p(layout.gutter).gap(12.0).children(|ui| {
        // Stable legend header
        ui.row().w_fill().items_center().gap(12.0).children(|ui| {
            legend_dot(ui, c_input, "输入");
            legend_dot(ui, c_cache, "缓存读取");
            legend_dot(ui, c_output, "输出");
            legend_dot(ui, c_bg, "后台与系统");
            ui.spacer();
            let hint = if let Some(idx) = pinned {
                format!("已固定 {} · 点击取消", daily[idx].date)
            } else {
                "悬停查看详细构成 · 点击可固定".into()
            };
            ui.text(hint)
                .text_size(px("fs-code"))
                .text_color(colors.tertiary)
                .no_shrink();
        });

        // Chart body: Y-axis labels + per-day interactive columns
        let mut hovered_bar: Option<HoverBar> = None;
        let mut clicked_idx = None;

        ui.row().w_fill().h(chart_h).children(|ui| {
            // Left Y-axis ticks
            ui.canvas(48.0, chart_h).passive().paint(move |p| {
                let (w, _) = p.size();
                let font = Font::ui(11.0);
                for step in 0..=2 {
                    let frac = step as f32 / 2.0;
                    let y = top_pad + plot_h * (1.0 - frac);
                    let label = format_tokens((peak as f64 * frac as f64).round() as u64);
                    let tw = p.measure(font, &label);
                    p.text(
                        font,
                        ((w - tw - 8.0).max(0.0), y - 6.0),
                        &label,
                        colors.tertiary,
                    );
                }
            });

            // Per-day interactive bar slots
            ui.row().fill().h(chart_h).children(|ui| {
                for (i, day) in daily.iter().enumerate() {
                    let day_data = day.clone();
                    let is_pinned = pinned == Some(i);
                    let show_default_label = i % label_stride == 0 || i + 1 == count;
                    let resp = ui.key(i, |ui| {
                        ui.canvas(Sizing::FILL, chart_h)
                            .aria_label(format!("{} {}", day_data.date, format_tokens(day_data.total)))
                            .paint(move |p| {
                                let (w, _) = p.size();
                                let is_hovered = p.response().hovered();
                                let active = is_hovered || is_pinned;
                                let font = Font::ui(11.0);

                                // Seamless horizontal gridlines spanning each slot
                                for step in 0..=2 {
                                    let frac = step as f32 / 2.0;
                                    let y = top_pad + plot_h * (1.0 - frac);
                                    p.rect(Rect::new(0.0, y, w, 1.0), colors.border_subtle);
                                }

                                // Clear highlight column backdrop + top accent indicator on hover / pin
                                if active {
                                    let bg_rect = Rect::new(
                                        2.0,
                                        top_pad - 2.0,
                                        (w - 4.0).max(2.0),
                                        plot_h + 6.0,
                                    );
                                    let fill = if is_pinned {
                                        colors.blue.alpha(if dark { 0.16 } else { 0.10 })
                                    } else {
                                        colors.blue.alpha(if dark { 0.12 } else { 0.07 })
                                    };
                                    p.rounded(bg_rect, 6.0, fill);
                                    p.rounded(
                                        Rect::new(
                                            bg_rect.x + 6.0,
                                            bg_rect.y,
                                            (bg_rect.w - 12.0).max(4.0),
                                            2.5,
                                        ),
                                        1.25,
                                        if is_pinned {
                                            colors.blue
                                        } else {
                                            colors.blue.alpha(0.75)
                                        },
                                    );
                                }

                                let base_bar_w = (w * 0.54).clamp(6.0, 26.0);
                                let bar_w = if active {
                                    (base_bar_w + 2.0).min((w - 6.0).max(base_bar_w))
                                } else {
                                    base_bar_w
                                };
                                let bx = (w - bar_w) * 0.5;
                                let mut bar_top = top_pad + plot_h;

                                if day_data.total > 0 {
                                    let total_h =
                                        ((day_data.total as f32 / peak as f32) * plot_h).max(5.5);
                                    let mut cur_bottom = top_pad + plot_h;
                                    let segments = [
                                        (day_data.cache_read, c_cache),
                                        (day_data.chat_input, c_input),
                                        (day_data.output, c_output),
                                        (day_data.background, c_bg),
                                    ];
                                    let sum_parts: u64 = segments.iter().map(|(v, _)| *v).sum();
                                    let denom = sum_parts.max(1) as f32;
                                    for (val, color) in segments {
                                        if val == 0 {
                                            continue;
                                        }
                                        let sh = (val as f32 / denom) * total_h;
                                        let y = (cur_bottom - sh).max(top_pad);
                                        let h_draw = (cur_bottom - y).max(1.5);
                                        let seg_color = if active {
                                            color
                                        } else {
                                            color.alpha(0.88)
                                        };
                                        p.rounded(Rect::new(bx, y, bar_w, h_draw), 2.5, seg_color);
                                        cur_bottom = y;
                                    }
                                    bar_top = cur_bottom;
                                } else {
                                    p.rounded(
                                        Rect::new(bx, top_pad + plot_h - 2.0, bar_w, 2.0),
                                        1.0,
                                        if active {
                                            colors.tertiary
                                        } else {
                                            colors.border
                                        },
                                    );
                                }

                                // Compact peak readout directly above hovered / pinned bar
                                if active && day_data.total > 0 {
                                    let val_label = format_tokens(day_data.total);
                                    let val_font = Font::ui(10.5).bold();
                                    let tw = p.measure(val_font, &val_label);
                                    let lx = ((w - tw) * 0.5).max(0.0);
                                    let ly = if bar_top <= top_pad + 18.0 {
                                        3.0
                                    } else {
                                        bar_top - 16.0
                                    };
                                    p.text(val_font, (lx, ly), &val_label, colors.primary);
                                }

                                if show_default_label || active {
                                    let tw = p.measure(font, &day_data.short_label);
                                    p.text(
                                        font,
                                        (((w - tw) * 0.5).max(0.0), top_pad + plot_h + 8.0),
                                        &day_data.short_label,
                                        if active {
                                            colors.primary
                                        } else {
                                            colors.tertiary
                                        },
                                    );
                                }
                            })
                    });
                    if resp.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                        hovered_bar = Some(HoverBar {
                            index: i,
                            rect: resp.rect(),
                        });
                    }
                    if resp.clicked() {
                        clicked_idx = Some(i);
                    }
                }
            });
        });

        let mut next_pin = pinned;
        if let Some(i) = clicked_idx {
            next_pin = if pinned == Some(i) { None } else { Some(i) };
            ui.local_mut("usage-chart-pin", || None::<usize>, |p| *p = next_pin);
        }

        // Smooth floating hover tooltip anchored beside the hovered bar
        let tip_alpha = ui.animate_curve(
            "usage-daily-tip",
            f32::from(hovered_bar.is_some()),
            fast_motion_factor(),
            ease_out,
        );
        let tip_bar = ui.local_mut("usage-daily-hover-last", || None::<HoverBar>, |slot| {
            if let Some(bar) = hovered_bar {
                *slot = Some(bar);
            } else if tip_alpha <= 0.01 {
                *slot = None;
            }
            *slot
        });
        if let Some(bar) = tip_bar
            && let Some(day) = daily.get(bar.index)
        {
            let side = if bar.index < count / 2 {
                Side::Right
            } else {
                Side::Left
            };
            usage_tooltip::daily_tooltip(
                ui,
                bar.rect,
                day,
                side,
                next_pin == Some(bar.index),
                tip_alpha,
                c_input,
                c_cache,
                c_output,
                c_bg,
            );
        }

        // Synchronous detail strip declared AFTER bar slots (zero 1-frame lag)
        let active_idx = hovered_bar.map(|b| b.index).or(next_pin);
        detail_strip(
            ui,
            active_idx.and_then(|i| daily.get(i)),
            active_idx.is_some() && hovered_bar.is_none() && next_pin.is_some(),
            c_input,
            c_cache,
            c_output,
            c_bg,
        );
    });
}

fn detail_strip(
    ui: &mut Ui<'_>,
    day: Option<&DailyUsage>,
    pinned_only: bool,
    c_input: Color,
    c_cache: Color,
    c_output: Color,
    c_bg: Color,
) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let strip_bg = if pinned_only {
        colors.blue.alpha(if dark { 0.14 } else { 0.07 })
    } else {
        colors.hover
    };
    ui.row()
        .w_fill()
        .px(12.0)
        .py(8.0)
        .gap(12.0)
        .items_center()
        .rounded(8.0)
        .bg(strip_bg)
        .children(|ui| {
            if let Some(d) = day {
                ui.text(&d.date)
                    .text_size(px("fs-code"))
                    .font_medium()
                    .text_color(colors.primary)
                    .no_shrink();
                if d.total == 0 {
                    ui.text("当日无 Token 消耗记录")
                        .text_size(px("fs-code"))
                        .text_color(colors.tertiary);
                } else {
                    ui.text(format!("共 {}", format_tokens(d.total)))
                        .text_size(px("fs-code"))
                        .font_semibold()
                        .text_color(colors.primary)
                        .no_shrink();
                    metric_chip(ui, c_input, "输入", format_tokens(d.chat_input));
                    metric_chip(ui, c_cache, "缓存", format_tokens(d.cache_read));
                    metric_chip(ui, c_output, "输出", format_tokens(d.output));
                    if d.background > 0 {
                        metric_chip(ui, c_bg, "后台", format_tokens(d.background));
                    }
                    ui.spacer();
                    let right = if let Some(top) = d.by_model.first() {
                        format!("{} · {} 次调用", top.model, d.calls)
                    } else {
                        format!("{} 次调用", d.calls)
                    };
                    ui.text(right)
                        .text_size(px("fs-code"))
                        .text_color(colors.tertiary)
                        .truncate();
                }
            } else {
                ui.text("将鼠标悬停在任意日期柱子上查看浮窗明细，点击可固定对比")
                    .text_size(px("fs-code"))
                    .text_color(colors.tertiary)
                    .truncate()
                    .w_fill();
            }
        });
}

fn metric_chip(ui: &mut Ui<'_>, color: Color, label: &str, value: String) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row().gap(4.0).items_center().children(|ui| {
        ui.canvas(6.0, 6.0).passive().paint(move |p| {
            p.rounded(Rect::new(0.0, 0.0, 6.0, 6.0), 3.0, color);
        });
        ui.text(format!("{label} {value}"))
            .text_size(px("fs-code"))
            .text_color(colors.secondary)
            .no_shrink();
    });
}

fn legend_dot(ui: &mut Ui<'_>, color: Color, label: &str) {
    let colors = skin::palette(ui.theme().is_dark());
    ui.row().gap(5.0).items_center().children(|ui| {
        ui.canvas(8.0, 8.0).passive().paint(move |p| {
            p.rounded(Rect::new(0.0, 0.0, 8.0, 8.0), 4.0, color);
        });
        ui.text(label)
            .text_size(px("fs-code"))
            .text_color(colors.secondary)
            .no_shrink();
    });
}

/// Interactive stacked horizontal proportion bar showing category breakdown.
/// Returns the hovered `(category, segment_rect)` so the caller can show a floating detail card.
pub fn composition_bar(
    ui: &mut Ui<'_>,
    segments: &[(UsageCategory, Color, u64)],
    total: u64,
    highlighted: Option<UsageCategory>,
) -> Option<(UsageCategory, Rect)> {
    let colors = skin::palette(ui.theme().is_dark());
    let active_segs: Vec<(UsageCategory, Color, u64)> =
        segments.iter().copied().filter(|(_, _, v)| *v > 0).collect();

    if total == 0 || active_segs.is_empty() {
        ui.canvas(Sizing::FILL, 12.0).passive().paint(move |p| {
            let (w, h) = p.size();
            p.rounded(Rect::new(0.0, 0.0, w, h), 6.0, colors.hover);
        });
        return None;
    }

    let mut hovered = None;
    ui.row().w_fill().h(12.0).gap(2.0).children(|ui| {
        for &(cat, color, val) in &active_segs {
            let weight = (val as f32).max(1.0);
            let dimmed = highlighted.is_some_and(|h| h != cat);
            let fill = if dimmed { color.alpha(0.38) } else { color };
            let resp = ui.key(cat, |ui| {
                ui.row()
                    .w(Sizing::Grow(weight))
                    .min_w(10.0)
                    .h(12.0)
                    .children(|ui| {
                        ui.canvas(Sizing::FILL, 12.0)
                            .aria_label(format!(
                                "用途分布 {} {}",
                                cat.label(),
                                format_tokens(val)
                            ))
                            .paint(move |p| {
                                let (w, h) = p.size();
                                let c = if p.response().hovered() { color } else { fill };
                                p.rounded(Rect::new(0.0, 0.0, w, h), 5.0, c);
                            })
                    })
            });
            if resp.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
                hovered = Some((cat, resp.rect()));
            }
        }
    });
    hovered
}

/// Compact inline horizontal fill bar for model & category rows.
pub fn ratio_bar(ui: &mut Ui<'_>, ratio: f32, color: Color) {
    let track = skin::palette(ui.theme().is_dark()).hover;
    let clamped = ratio.clamp(0.0, 1.0);
    ui.canvas(Sizing::FILL, 6.0).passive().paint(move |p| {
        let (w, h) = p.size();
        p.rounded(Rect::new(0.0, 0.0, w, h), 3.0, track);
        if clamped > 0.0 {
            let fill = (w * clamped).max(4.0).min(w);
            p.rounded(Rect::new(0.0, 0.0, fill, h), 3.0, color);
        }
    });
}

/// Shimmer phase in `[-0.35, 1.35]` matching `chat_ui::skeleton`.
pub fn shimmer_phase(motion: f32) -> f32 {
    if motion <= 0.0 {
        return 0.45;
    }
    let raw = (now_ms() % 1400) as f32 / 1400.0;
    let eased = raw * raw * (3.0 - 2.0 * raw);
    -0.35 + eased * 1.70
}

/// Sweeping shimmer bar for loading skeletons.
pub fn shimmer_bar(ui: &mut Ui<'_>, width: impl Into<Sizing>, height: f32, radius: f32, phase: f32) {
    let colors = skin::palette(ui.theme().is_dark());
    let base = colors.skeleton_base;
    let shine = colors.skeleton_shine;
    ui.canvas(width, height).passive().paint(move |p| {
        let (w, h) = p.size();
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        p.rounded(Rect::new(0.0, 0.0, w, h), radius, base);
        let center = phase * w;
        let band = (w * 0.46).max(48.0);
        for step in 0..8 {
            let frac = 1.0 - step as f32 / 8.0;
            let half = band * 0.5 * frac;
            let x0 = (center - half).max(0.0);
            let x1 = (center + half).min(w);
            if x1 - x0 >= 8.0 {
                p.rounded(Rect::new(x0, 0.0, x1 - x0, h), radius, shine.alpha(0.09));
            }
        }
    });
}
