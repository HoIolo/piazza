use cpui::{Color, CursorIcon, IconName, Rect, Sizing, Ui};

use super::{
    list_primitives, primitives,
    usage_charts::{
        self, category_color, format_pct, format_tokens, model_color, shimmer_bar, shimmer_phase,
    },
    usage_tooltip,
};
use crate::{
    background::Job,
    chat_ui::motion::ease_out,
    sidebar_icons::actions as icons,
    skin,
    skin_tokens::{fast_motion_factor, px},
    usage::{self, UsageCategory, UsageRange, UsageReport},
};

#[derive(Default)]
pub(super) struct UsagePane {
    range: UsageRange,
    report: Option<UsageReport>,
    pending: Option<Job<UsageReport>>,
    error: Option<String>,
}

impl UsagePane {
    #[cfg(test)]
    pub(super) fn set_preview_report(&mut self, report: UsageReport) {
        self.report = Some(report);
        self.pending = None;
        self.error = None;
    }

    pub(super) fn ui(&mut self, ui: &mut Ui<'_>) {
        if self.report.is_none() && self.pending.is_none() && self.error.is_none() {
            self.load(ui);
        }
        if let Some(res) = self.pending.as_ref().and_then(Job::poll) {
            self.pending = None;
            match res {
                Ok(report) => {
                    self.report = Some(report);
                    self.error = None;
                }
                Err(err) => self.error = Some(err),
            }
        }
        self.toolbar(ui);
        if let Some(err) = &self.error {
            crate::timeline_blocks::error_banner(ui, err);
        }
        if self.report.is_none() && self.pending.is_some() {
            usage_skeleton(ui);
            return;
        }
        let Some(report) = self.report.clone() else {
            return;
        };
        kpi_grid(ui, &report);
        primitives::card(ui, Some("每日消耗趋势"), |ui| {
            usage_charts::daily_chart(ui, &report.daily);
        });
        category_card(ui, &report);
        model_card(ui, &report);
    }

    fn toolbar(&mut self, ui: &mut Ui<'_>) {
        let colors = skin::palette(ui.theme().is_dark());
        let loading = self.pending.is_some();
        ui.row()
            .w_fill()
            .pb(px("sp-4"))
            .gap(skin::layout().medium)
            .items_center()
            .children(|ui| {
                if let Some(code) = primitives::segmented(
                    ui,
                    &[("7d", "近 7 天"), ("30d", "近 30 天"), ("all", "全部时间")],
                    self.range.code(),
                ) {
                    self.range = UsageRange::from_code(code);
                    self.load(ui);
                }
                if let Some(r) = &self.report {
                    ui.text(format!("已扫描 {} 条会话记录", r.session_files))
                        .text_size(px("fs-code"))
                        .text_color(colors.tertiary);
                } else if loading {
                    ui.text("正在汇总会话与后台任务用量…")
                        .text_size(px("fs-code"))
                        .text_color(colors.tertiary);
                }
                ui.spacer();
                let label = if loading { "汇总中…" } else { "刷新" };
                if list_primitives::pill_button(ui, Some(icons::UNDO), label, loading) {
                    self.load(ui);
                }
            });
    }

    fn load(&mut self, ui: &Ui<'_>) {
        let range = self.range;
        self.error = None;
        self.pending = Some(Job::run(ui.waker(), move || usage::scan(range)));
    }
}

/// Calm, card-aligned skeleton matching the real Token Usage page geometry.
fn usage_skeleton(ui: &mut Ui<'_>) {
    let motion = ui.theme().motion;
    if motion > 0.0 {
        ui.request_repaint();
    }
    let phase = shimmer_phase(motion);
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());

    // 4 KPI skeleton cards
    ui.row()
        .w_fill()
        .pb(px("sp-6"))
        .gap(layout.medium)
        .children(|ui| {
            for _ in 0..4 {
                ui.column()
                    .fill()
                    .p(layout.gutter)
                    .gap(10.0)
                    .rounded(layout.card)
                    .border(1, colors.border)
                    .bg(colors.surface)
                    .children(|ui| {
                        shimmer_bar(ui, 86.0, 12.0, 4.0, phase);
                        shimmer_bar(ui, 108.0, 26.0, 6.0, phase);
                        shimmer_bar(ui, Sizing::FILL, 11.0, 4.0, phase);
                    });
            }
        });

    // Daily chart skeleton card
    primitives::card(ui, Some("每日消耗趋势"), |ui| {
        ui.column().w_fill().p(layout.gutter).gap(14.0).children(|ui| {
            ui.row().w_fill().gap(14.0).items_center().children(|ui| {
                for w in [52.0, 68.0, 48.0, 74.0] {
                    shimmer_bar(ui, w, 11.0, 4.0, phase);
                }
                ui.spacer();
                shimmer_bar(ui, 132.0, 11.0, 4.0, phase);
            });
            let heights = [
                34.0, 56.0, 42.0, 24.0, 68.0, 96.0, 52.0, 44.0, 82.0, 112.0, 64.0, 48.0, 74.0,
                88.0,
            ];
            ui.row()
                .w_fill()
                .h(148.0)
                .px(12.0)
                .pb(8.0)
                .gap(12.0)
                .items_end()
                .children(|ui| {
                    for bh in heights {
                        ui.column()
                            .fill()
                            .justify_end()
                            .items_center()
                            .gap(8.0)
                            .children(|ui| {
                                shimmer_bar(ui, 20.0, bh, 4.0, phase);
                                shimmer_bar(ui, 26.0, 9.0, 3.0, phase);
                            });
                    }
                });
            shimmer_bar(ui, Sizing::FILL, 32.0, 8.0, phase);
        });
    });

    // Breakdown skeleton card
    primitives::card(ui, Some("按用途分布（含后台记忆整理）"), |ui| {
        ui.column().w_fill().p(layout.gutter).gap(12.0).children(|ui| {
            shimmer_bar(ui, Sizing::FILL, 10.0, 5.0, phase);
        });
        for _ in 0..3 {
            primitives::divider(ui);
            ui.row()
                .w_fill()
                .px(layout.gutter)
                .py(14.0)
                .gap(layout.medium)
                .items_center()
                .children(|ui| {
                    ui.column().w(168.0).gap(6.0).children(|ui| {
                        shimmer_bar(ui, 104.0, 13.0, 4.0, phase);
                        shimmer_bar(ui, 146.0, 10.0, 4.0, phase);
                    });
                    ui.row().fill().items_center().children(|ui| {
                        shimmer_bar(ui, Sizing::FILL, 6.0, 3.0, phase);
                    });
                    ui.column().w(84.0).items_end().gap(6.0).children(|ui| {
                        shimmer_bar(ui, 58.0, 13.0, 4.0, phase);
                        shimmer_bar(ui, 36.0, 10.0, 4.0, phase);
                    });
                });
        }
    });
}

fn kpi_grid(ui: &mut Ui<'_>, report: &UsageReport) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let syntax = skin::syntax(dark);
    let t = &report.totals;
    let bg = &report.background_totals;
    let hit = (t.cache_hit_ratio() * 100.0).round() as u32;
    let io_total = t.input + t.output;

    ui.row()
        .w_fill()
        .pb(px("sp-6"))
        .gap(skin::layout().medium)
        .children(|ui| {
            kpi_card(
                ui,
                IconName::Sparkle,
                colors.blue,
                "总消耗 Token",
                &format_tokens(t.total),
                &format!("共 {} 次模型调用", t.calls),
            );
            kpi_card(
                ui,
                IconName::ArrowUpRight,
                syntax.variable,
                "新增输入 / 输出",
                &format_tokens(io_total),
                &format!(
                    "输入 {} · 输出 {}",
                    format_tokens(t.input),
                    format_tokens(t.output)
                ),
            );
            kpi_card(
                ui,
                IconName::Layers,
                colors.diff_add,
                "缓存读取",
                &format_tokens(t.cache_read),
                &format!("提示词缓存命中率 {hit}%"),
            );
            kpi_card(
                ui,
                IconName::Wrench,
                syntax.literal,
                "后台与系统任务",
                &format_tokens(bg.total),
                &format!(
                    "占比 {} · {} 次调用",
                    format_pct(bg.total, t.total),
                    bg.calls
                ),
            );
        });
}

fn kpi_card(
    ui: &mut Ui<'_>,
    icon: IconName,
    accent: Color,
    title: &str,
    value: &str,
    sub: &str,
) {
    let layout = skin::layout();
    let colors = skin::palette(ui.theme().is_dark());
    ui.column()
        .fill()
        .p(layout.gutter)
        .gap(6.0)
        .rounded(layout.card)
        .border(1, colors.border)
        .bg(colors.surface)
        .children(|ui| {
            ui.row().w_fill().gap(6.0).items_center().children(|ui| {
                ui.icon(icon).size(14).text_color(accent).passive();
                ui.text(title)
                    .text_size(px("fs-code"))
                    .text_color(colors.secondary)
                    .truncate();
            });
            ui.text(value)
                .text_size(22.0)
                .font_semibold()
                .text_color(colors.primary);
            ui.text(sub)
                .text_size(px("fs-code"))
                .text_color(colors.tertiary)
                .truncate()
                .w_fill();
        });
}

#[derive(Clone, Copy)]
struct CatHover {
    cat: UsageCategory,
    rect: Rect,
}

fn category_card(ui: &mut Ui<'_>, report: &UsageReport) {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let total = report.totals.total;
    let segments: Vec<(UsageCategory, Color, u64)> = report
        .by_category
        .iter()
        .map(|(cat, c)| (*cat, category_color(*cat, dark), c.total))
        .collect();
    let visible: Vec<_> = report
        .by_category
        .iter()
        .filter(|(cat, c)| {
            c.total > 0
                || matches!(
                    cat,
                    UsageCategory::Chat
                        | UsageCategory::Compaction
                        | UsageCategory::MemoryExtract
                        | UsageCategory::MemoryDream
                        | UsageCategory::Title
                )
        })
        .collect();

    let prev_row_hover = ui.local("usage-cat-row-hover", || None::<UsageCategory>);
    let mut bar_hover: Option<CatHover> = None;
    let mut row_hover: Option<CatHover> = None;

    primitives::card(ui, Some("按用途分布（含后台记忆整理）"), |ui| {
        ui.column().w_fill().p(layout.gutter).gap(8.0).children(|ui| {
            bar_hover = usage_charts::composition_bar(ui, &segments, total, prev_row_hover)
                .map(|(cat, rect)| CatHover { cat, rect });
        });
        for &(cat, counts) in &visible {
            primitives::divider(ui);
            let color = category_color(*cat, dark);
            let ratio = if total > 0 {
                counts.total as f32 / total as f32
            } else {
                0.0
            };
            let pending_telemetry = counts.calls == 0 && cat.is_realtime_log_only();
            let linked = bar_hover.is_some_and(|h| h.cat == *cat);
            let (_, resp) = ui.key(*cat, |ui| {
                let mut row = ui
                    .row()
                    .w_fill()
                    .px(layout.gutter)
                    .py(12.0)
                    .gap(layout.medium)
                    .items_center();
                if linked {
                    row = row.bg(colors.hover);
                } else if counts.total > 0 {
                    row = row.hover(|s| s.bg(colors.hover));
                }
                row.children_with_response(|ui| {
                    ui.canvas(8.0, 8.0).passive().paint(move |p| {
                        p.rounded(Rect::new(0.0, 0.0, 8.0, 8.0), 4.0, color);
                    });
                    ui.column().w(260.0).gap(2.0).children(|ui| {
                        ui.text(cat.label())
                            .text_size(px("fs-body"))
                            .text_color(colors.primary)
                            .truncate();
                        let sub = if pending_telemetry {
                            "尚无新记录（新调用自动累计）".into()
                        } else if counts.cache_read > 0 {
                            format!(
                                "{} 次 · 输入 {} · 缓存 {} · 输出 {}",
                                counts.calls,
                                format_tokens(counts.input),
                                format_tokens(counts.cache_read),
                                format_tokens(counts.output)
                            )
                        } else {
                            format!(
                                "{} 次 · 输入 {} · 输出 {}",
                                counts.calls,
                                format_tokens(counts.input),
                                format_tokens(counts.output)
                            )
                        };
                        ui.text(sub)
                            .text_size(px("fs-code"))
                            .text_color(colors.tertiary)
                            .truncate();
                    });
                    ui.row().fill().items_center().children(|ui| {
                        usage_charts::ratio_bar(ui, ratio, color);
                    });
                    ui.column().w(96.0).items_end().gap(2.0).children(|ui| {
                        if pending_telemetry {
                            ui.text("—")
                                .text_size(px("fs-body"))
                                .text_color(colors.tertiary);
                            ui.text("待采集")
                                .text_size(px("fs-code"))
                                .text_color(colors.tertiary);
                        } else {
                            ui.text(format_tokens(counts.total))
                                .text_size(px("fs-body"))
                                .font_medium()
                                .text_color(colors.primary);
                            ui.text(format_pct(counts.total, total))
                                .text_size(px("fs-code"))
                                .text_color(colors.tertiary);
                        }
                    });
                })
            });
            if counts.total > 0 && resp.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
                row_hover = Some(CatHover {
                    cat: *cat,
                    rect: resp.rect(),
                });
            }
        }
        if report.background_log_entries == 0 {
            primitives::divider(ui);
            ui.row()
                .w_fill()
                .px(layout.gutter)
                .py(10.0)
                .children(|ui| {
                    ui.text("说明：历史会话中的主对话、上下文压缩与任务编排已自动回溯；后台记忆提炼、Dream 整理与标题生成从当前版本起随调用实时记录。")
                        .text_size(px("fs-code"))
                        .text_color(colors.tertiary)
                        .w_fill();
                });
        }
    });

    ui.local_mut("usage-cat-row-hover", || None::<UsageCategory>, |slot| {
        *slot = row_hover.map(|h| h.cat);
    });

    let active_hover = bar_hover.or(row_hover);
    let alpha = ui.animate_curve(
        "usage-cat-tip",
        f32::from(active_hover.is_some()),
        fast_motion_factor(),
        ease_out,
    );
    let tip_target = ui.local_mut("usage-cat-tip-last", || None::<CatHover>, |slot| {
        if let Some(h) = active_hover {
            *slot = Some(h);
        } else if alpha <= 0.01 {
            *slot = None;
        }
        *slot
    });
    if let Some(target) = tip_target
        && let Some((_, counts)) = report.by_category.iter().find(|(c, _)| *c == target.cat)
        && counts.total > 0
    {
        usage_tooltip::counts_tooltip(
            ui,
            target.rect,
            target.cat.label(),
            None,
            category_color(target.cat, dark),
            counts,
            total,
            alpha,
        );
    }
}

#[derive(Clone, Copy)]
struct ModelHover {
    index: usize,
    rect: Rect,
}

fn model_card(ui: &mut Ui<'_>, report: &UsageReport) {
    let dark = ui.theme().is_dark();
    let layout = skin::layout();
    let colors = skin::palette(dark);
    let total = report.totals.total;
    let mut hovered_model: Option<ModelHover> = None;

    primitives::card(ui, Some("按模型消耗明细"), |ui| {
        if report.by_model.is_empty() {
            list_primitives::empty_state(ui, "当前时间范围内暂无 Token 消耗记录");
            return;
        }
        for (idx, item) in report.by_model.iter().enumerate() {
            if idx > 0 {
                primitives::divider(ui);
            }
            let color = model_color(idx, dark);
            let ratio = if total > 0 {
                item.counts.total as f32 / total as f32
            } else {
                0.0
            };
            let (_, resp) = ui.key(idx, |ui| {
                ui.column()
                    .w_fill()
                    .px(layout.gutter)
                    .py(12.0)
                    .gap(8.0)
                    .hover(|s| s.bg(colors.hover))
                    .children_with_response(|ui| {
                        ui.row().w_fill().gap(8.0).items_center().children(|ui| {
                            ui.canvas(8.0, 8.0)
                                .passive()
                                .aria_label(format!("模型消耗 {}", item.model))
                                .paint(move |p| {
                                    p.rounded(Rect::new(0.0, 0.0, 8.0, 8.0), 4.0, color);
                                });
                            ui.text(&item.model)
                                .text_size(px("fs-body"))
                                .font_medium()
                                .text_color(colors.primary)
                                .truncate();
                            if !item.provider.is_empty() {
                                primitives::pill(ui, &item.provider, colors.secondary, colors.hover);
                            }
                            ui.spacer();
                            ui.text(format_tokens(item.counts.total))
                                .text_size(px("fs-body"))
                                .font_medium()
                                .text_color(colors.primary);
                            ui.text(format!("({})", format_pct(item.counts.total, total)))
                                .text_size(px("fs-code"))
                                .text_color(colors.tertiary);
                        });
                        usage_charts::ratio_bar(ui, ratio, color);
                        ui.row().w_fill().gap(14.0).items_center().children(|ui| {
                            let detail = format!(
                                "{} 次调用 · 输入 {} · 缓存读取 {} · 输出 {}",
                                item.counts.calls,
                                format_tokens(item.counts.input),
                                format_tokens(item.counts.cache_read),
                                format_tokens(item.counts.output),
                            );
                            ui.text(detail)
                                .text_size(px("fs-code"))
                                .text_color(colors.tertiary)
                                .truncate()
                                .w_fill();
                        });
                    })
            });
            if resp.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
                hovered_model = Some(ModelHover {
                    index: idx,
                    rect: resp.rect(),
                });
            }
        }
    });

    let alpha = ui.animate_curve(
        "usage-model-tip",
        f32::from(hovered_model.is_some()),
        fast_motion_factor(),
        ease_out,
    );
    let tip_target = ui.local_mut("usage-model-tip-last", || None::<ModelHover>, |slot| {
        if let Some(h) = hovered_model {
            *slot = Some(h);
        } else if alpha <= 0.01 {
            *slot = None;
        }
        *slot
    });
    if let Some(target) = tip_target
        && let Some(item) = report.by_model.get(target.index)
    {
        usage_tooltip::counts_tooltip(
            ui,
            target.rect,
            &item.model,
            Some(&item.provider),
            model_color(target.index, dark),
            &item.counts,
            total,
            alpha,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{DailyUsage, ModelUsage, TokenCounts};
    use cpui::{App, Context, Offscreen};

    fn sample_report() -> UsageReport {
        let mut daily = Vec::new();
        for (i, total) in [
            120_000u64, 480_000, 310_000, 0, 890_000, 1_450_000, 760_000, 620_000, 1_120_000,
            540_000, 980_000, 1_840_000, 1_260_000, 1_580_000,
        ]
        .into_iter()
        .enumerate()
        {
            let bg = if total > 0 { total / 20 } else { 0 };
            let cache = (total.saturating_sub(bg)) * 75 / 100;
            let input = (total.saturating_sub(bg)) * 18 / 100;
            let output = total.saturating_sub(bg + cache + input);
            let chat_total = total.saturating_sub(bg);
            let mut by_category = Vec::new();
            let mut by_model = Vec::new();
            if total > 0 {
                by_category.push((
                    UsageCategory::Chat,
                    TokenCounts {
                        input,
                        output,
                        cache_read: cache,
                        cache_write: 0,
                        reasoning: output / 3,
                        total: chat_total,
                        calls: 15,
                    },
                ));
                if bg > 0 {
                    let comp = bg * 7 / 10;
                    let dream = bg.saturating_sub(comp);
                    by_category.push((
                        UsageCategory::Compaction,
                        TokenCounts {
                            input: comp * 8 / 10,
                            output: comp - comp * 8 / 10,
                            total: comp,
                            calls: 2,
                            ..Default::default()
                        },
                    ));
                    if dream > 0 {
                        by_category.push((
                            UsageCategory::MemoryDream,
                            TokenCounts {
                                input: dream * 8 / 10,
                                output: dream - dream * 8 / 10,
                                total: dream,
                                calls: 1,
                                ..Default::default()
                            },
                        ));
                    }
                }
                let m1_total = total * 78 / 100;
                let m2_total = total.saturating_sub(m1_total);
                by_model.push(ModelUsage {
                    provider: "magpie".into(),
                    model: "DeepSeek Flash".into(),
                    counts: TokenCounts {
                        input: input * 78 / 100,
                        output: output * 78 / 100,
                        cache_read: cache * 78 / 100,
                        total: m1_total,
                        calls: 14,
                        ..Default::default()
                    },
                });
                if m2_total > 0 {
                    by_model.push(ModelUsage {
                        provider: "anthropic".into(),
                        model: "claude-sonnet-4-6".into(),
                        counts: TokenCounts {
                            input: input.saturating_sub(input * 78 / 100),
                            output: output.saturating_sub(output * 78 / 100),
                            cache_read: cache.saturating_sub(cache * 78 / 100),
                            total: m2_total,
                            calls: 4,
                            ..Default::default()
                        },
                    });
                }
            }
            daily.push(DailyUsage {
                date: format!("2026-12-{:02}", 11 + i),
                short_label: format!("12/{}", 11 + i),
                input: input + bg * 8 / 10,
                chat_input: input,
                cache_read: cache,
                cache_write: 0,
                output,
                reasoning: output / 3,
                background: bg,
                total,
                calls: if total > 0 { 18 } else { 0 },
                by_category,
                by_model,
            });
        }
        UsageReport {
            totals: TokenCounts {
                input: 2_180_000,
                output: 860_000,
                cache_read: 8_910_000,
                cache_write: 140_000,
                reasoning: 320_000,
                total: 11_950_000,
                calls: 234,
            },
            background_totals: TokenCounts {
                input: 445_000,
                output: 92_000,
                cache_read: 0,
                cache_write: 0,
                reasoning: 0,
                total: 537_000,
                calls: 31,
            },
            by_model: vec![
                ModelUsage {
                    provider: "magpie".into(),
                    model: "DeepSeek Flash".into(),
                    counts: TokenCounts {
                        input: 1_540_000,
                        output: 610_000,
                        cache_read: 6_820_000,
                        cache_write: 0,
                        reasoning: 210_000,
                        total: 8_970_000,
                        calls: 182,
                    },
                },
                ModelUsage {
                    provider: "anthropic".into(),
                    model: "claude-sonnet-4-6".into(),
                    counts: TokenCounts {
                        input: 640_000,
                        output: 250_000,
                        cache_read: 2_090_000,
                        cache_write: 140_000,
                        reasoning: 110_000,
                        total: 2_980_000,
                        calls: 52,
                    },
                },
            ],
            by_category: vec![
                (
                    UsageCategory::Chat,
                    TokenCounts {
                        input: 1_735_000,
                        output: 768_000,
                        cache_read: 8_910_000,
                        cache_write: 140_000,
                        reasoning: 320_000,
                        total: 11_413_000,
                        calls: 203,
                    },
                ),
                (
                    UsageCategory::Compaction,
                    TokenCounts {
                        input: 350_000,
                        output: 66_000,
                        total: 416_000,
                        calls: 18,
                        ..Default::default()
                    },
                ),
                (
                    UsageCategory::Orchestration,
                    TokenCounts {
                        input: 95_000,
                        output: 26_000,
                        total: 121_000,
                        calls: 13,
                        ..Default::default()
                    },
                ),
                (UsageCategory::MemoryExtract, TokenCounts::default()),
                (UsageCategory::MemoryDream, TokenCounts::default()),
                (UsageCategory::Title, TokenCounts::default()),
            ],
            daily,
            session_files: 133,
            background_log_entries: 0,
        }
    }

    #[test]
    fn usage_pane_renders_charts_hover_and_loading_cleanly() {
        struct Host(UsagePane);
        impl App for Host {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                let colors = skin::palette(ui.theme().is_dark());
                ui.scroll()
                    .fill()
                    .bg(colors.canvas)
                    .p(24.0)
                    .children(|ui| self.0.ui(ui));
            }
        }

        // 1. Populated chart + floating tooltip on hover (light mode)
        let mut host = Host(UsagePane {
            report: Some(sample_report()),
            ..UsagePane::default()
        });
        let mut ctx = Context::new(cpui::Theme {
            motion: 0.0,
            ..skin::theme(false)
        });
        let mut target = Offscreen::new(980.0, 1240.0, 1.0).unwrap();
        for _ in 0..2 {
            ctx.frame(&mut target, &mut host);
        }
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            crate::settings::visual::save(&target, "usage-pane-light");
        }

        let find_center = |ctx: &mut Context, prefix: &str| -> (f32, f32) {
            let tree = ctx.accessibility();
            let (_, node) = tree
                .nodes
                .iter()
                .find(|(_, n)| n.label().is_some_and(|l| l.starts_with(prefix)))
                .unwrap_or_else(|| panic!("missing accessibility node starting with {prefix}"));
            let b = node.bounds().expect("node must have bounds");
            (((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32)
        };

        // Hover onto bar 2026-12-22 -> floating tooltip on left
        ctx.input.pointer = Some(find_center(&mut ctx, "2026-12-22"));
        assert!(
            ctx.hover_changed(),
            "hovering into a day bar slot must trigger a CPUI hover redraw"
        );
        ctx.frame(&mut target, &mut host);
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            crate::settings::visual::save(&target, "usage-daily-hover-light");
        }

        // Sweep sideways to adjacent day bar 2026-12-23: passive tooltip must not steal hover
        ctx.input.pointer = Some(find_center(&mut ctx, "2026-12-23"));
        assert!(
            ctx.hover_changed(),
            "moving across adjacent day bar slots must trigger hover_changed"
        );
        ctx.frame(&mut target, &mut host);

        // Hover on composition_bar segment ("上下文压缩") -> category tooltip + linked row highlight
        ctx.input.pointer = Some(find_center(&mut ctx, "用途分布 上下文压缩"));
        assert!(
            ctx.hover_changed(),
            "hovering composition_bar segment must trigger hover_changed"
        );
        ctx.frame(&mut target, &mut host);
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            crate::settings::visual::save(&target, "usage-category-hover-light");
        }

        // Hover on model row ("DeepSeek Flash") -> model tooltip
        let (mx, my) = find_center(&mut ctx, "模型消耗 DeepSeek Flash");
        ctx.input.pointer = Some((mx + 80.0, my + 12.0));
        assert!(
            ctx.hover_changed(),
            "hovering model row must trigger hover_changed"
        );
        ctx.frame(&mut target, &mut host);
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            crate::settings::visual::save(&target, "usage-model-hover-light");
        }

        // 2. Dark mode daily hover tooltip preview
        let mut dark_ctx = Context::new(cpui::Theme {
            motion: 0.0,
            ..skin::theme(true)
        });
        let mut dark_target = Offscreen::new(980.0, 1180.0, 1.0).unwrap();
        for _ in 0..2 {
            dark_ctx.frame(&mut dark_target, &mut host);
        }
        dark_ctx.input.pointer = Some(find_center(&mut dark_ctx, "2026-12-22"));
        assert!(dark_ctx.hover_changed());
        dark_ctx.frame(&mut dark_target, &mut host);
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            crate::settings::visual::save(&dark_target, "usage-daily-hover-dark");
        }
    }

    #[test]
    fn usage_daily_hover_works_inside_full_piazza_settings_overlay() {
        let mut app = crate::visual::Preview(crate::visual_fixture::fixture(false));
        app.0.settings.open_tab("usage");

        let mut ctx = Context::new(cpui::Theme {
            motion: 0.0,
            ..skin::theme(false)
        });
        let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
        // Run initial frame so Settings syncs cwd before injecting preview report
        ctx.frame(&mut target, &mut app);
        app.0.settings.set_usage_preview(sample_report());
        for _ in 0..3 {
            ctx.frame(&mut target, &mut app);
        }

        // Find the accessibility node for day "2026-12-22" inside Settings overlay
        let tree = ctx.accessibility();
        let (_, bar) = tree
            .nodes
            .iter()
            .find(|(_, n)| n.label().is_some_and(|l| l.starts_with("2026-12-22")))
            .expect("2026-12-22 bar slot must be present in full Piazza settings overlay");
        let b = bar.bounds().expect("bar slot must have layout bounds");
        let cx = ((b.x0 + b.x1) * 0.5) as f32;
        let cy = ((b.y0 + b.y1) * 0.5) as f32;

        ctx.input.pointer = Some((cx, cy));
        assert!(
            ctx.hover_changed(),
            "hovering 2026-12-22 inside full Piazza Settings overlay must trigger hover_changed"
        );
        ctx.frame(&mut target, &mut app);
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            crate::settings::visual::save(&target, "usage-full-app-hover");
        }

        // Sweep directly onto adjacent day 2026-12-23
        let tree2 = ctx.accessibility();
        let (_, next_bar) = tree2
            .nodes
            .iter()
            .find(|(_, n)| n.label().is_some_and(|l| l.starts_with("2026-12-23")))
            .expect("2026-12-23 bar slot must be present");
        let b2 = next_bar.bounds().unwrap();
        ctx.input.pointer = Some((((b2.x0 + b2.x1) * 0.5) as f32, ((b2.y0 + b2.y1) * 0.5) as f32));
        assert!(
            ctx.hover_changed(),
            "sweeping onto adjacent bar while floating tooltip is open must trigger hover_changed"
        );
        ctx.frame(&mut target, &mut app);
    }
}
