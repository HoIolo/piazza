use std::f32::consts::{FRAC_PI_2, TAU};

use cpui::{Align, Color, Place, Rect, Side, Sizing, Stroke, Ui};

use crate::{
    chat::Chat,
    chat_ui::{
        motion,
        token_metrics::{SessionTokenSummary, format_tps},
    },
    skin,
    skin_tokens::motion_factor,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ContextZone {
    Normal,
    Warning,
    Critical,
}

impl ContextZone {
    fn from_usage(used: u64, total: u64, threshold: Option<u64>) -> Self {
        let ratio = if total > 0 {
            used as f32 / total as f32
        } else {
            0.0
        };
        if ratio >= 0.95 {
            Self::Critical
        } else if threshold.is_some_and(|t| used >= t) || ratio >= 0.80 {
            Self::Warning
        } else {
            Self::Normal
        }
    }

    fn colors(self, palette: skin::Palette) -> (Color, Color, Color) {
        let white = Color::hex(0xffffff);
        match self {
            Self::Normal => {
                let start = palette.blue;
                let end = palette.blue.mix(Color::hex(0x38bdf8), 0.55).mix(white, 0.14);
                (start, end, white)
            }
            Self::Warning => {
                let start = palette.orange_access;
                let end = palette.orange_access.mix(Color::hex(0xfde047), 0.42);
                (start, end, end)
            }
            Self::Critical => {
                let start = palette.diff_del;
                let end = palette.diff_del.mix(white, 0.24);
                (start, end, end)
            }
        }
    }
}

pub fn context_ring(chat: &Chat, ui: &mut Ui<'_>) {
    let Some(total) = chat.current_context_window().filter(|&w| w > 0) else {
        return;
    };
    let used = chat
        .context_usage
        .map(|(t, _)| t)
        .filter(|&t| t > 0 || !chat.busy())
        .unwrap_or_else(|| {
            let msg_chars: usize = chat
                .messages
                .iter()
                .chain(chat.ui.live_rounds.iter())
                .map(|m| m.text.len() + m.thinking.len())
                .sum();
            let live_chars = chat.prompt.as_deref().map_or(0, str::len)
                + chat.stream.len()
                + chat.thinking_stream.len()
                + chat.draft.len();
            (msg_chars + live_chars) as u64 / 3
        });
    let ratio = (used as f32 / total as f32).clamp(0.0, 1.0);
    let threshold = chat
        .active_context_policy()
        .and_then(|p| p.threshold())
        .filter(|&t| t > 0 && t < total);
    let zone = ContextZone::from_usage(used, total, threshold);
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let (bar_start, bar_end, badge_ink) = zone.colors(colors);

    let ring_ratio = ui.animate_curve(
        "ctx-ring-fill",
        ratio,
        motion_factor("dur-slow"),
        motion::ease,
    );

    let track =
        Color::hex(if dark { 0xffffff } else { 0x000000 }).alpha(if dark { 0.16 } else { 0.13 });
    let rest_fill = match zone {
        ContextZone::Normal => Color::hex(if dark { 0xffffff } else { 0x000000 })
            .alpha(if dark { 0.56 } else { 0.48 }),
        ContextZone::Warning => colors.orange_access,
        ContextZone::Critical => colors.diff_del,
    };
    let hover_fill = match zone {
        ContextZone::Normal => colors.blue,
        ContextZone::Warning => colors.orange_access,
        ContextZone::Critical => colors.diff_del,
    };
    let hover_bg = colors.hover;

    let trigger = ui
        .row()
        .w(22.0)
        .h(22.0)
        .offset(0.0, 0.5)
        .children(|ui| {
            ui.canvas(22.0, 22.0).rounded(11.0).paint(move |p| {
                let is_hov = p.response().hovered();
                if is_hov {
                    p.rounded(Rect::new(0.0, 0.0, 22.0, 22.0), 11.0, hover_bg);
                }
                let s = 16.0 / 18.0;
                let (cx, cy, r, sw) = (11.0, 11.0, 6.4 * s, 2.15 * s);
                let glow = is_hov || zone != ContextZone::Normal;
                let stroke_color = if is_hov { hover_fill } else { rest_fill };
                p.strokes(&[Stroke::Circle(cx, cy, r)], sw, track);
                let sweep = if used > 0 {
                    (TAU * ring_ratio.min(0.999)).max(0.24)
                } else {
                    0.0
                };
                if sweep > 0.01 {
                    let end = -FRAC_PI_2 + sweep;
                    if glow {
                        p.strokes(
                            &[Stroke::Arc(cx, cy, r, -FRAC_PI_2, end)],
                            sw + 2.4 * s,
                            stroke_color.alpha(if zone == ContextZone::Normal { 0.20 } else { 0.24 }),
                        );
                    }
                    p.strokes(&[Stroke::Arc(cx, cy, r, -FRAC_PI_2, end)], sw, stroke_color);
                }
            })
        });

    let hovered = trigger.hovered();
    let shown = ui.animate_curve(
        "ctx-ring-tip",
        f32::from(hovered),
        motion_factor("dur-fast"),
        motion::ease,
    );
    let bar_fill = ui.animate_curve(
        "ctx-bar-fill",
        if hovered { ratio } else { 0.0 },
        motion_factor("dur-slow"),
        motion::ease,
    );

    if shown > 0.01 {
        let session = SessionTokenSummary::from_chat(chat);
        let remaining = total.saturating_sub(used);
        let pct_label = format_percent(used, total);
        let threshold_ratio = threshold.map(|t| (t as f32 / total as f32).clamp(0.05, 0.96));
        let anchor = trigger.rect();
        let place = Place::Anchored {
            anchor: Rect::new(anchor.x, anchor.y - 6.0, anchor.w, anchor.h),
            side: Side::Top,
            align: Align::Center,
        };
        let ink = Color::hex(0xffffff);
        let card_bg = Color::hex(if dark { 0x222428 } else { 0x18191c });

        ui.passive_overlay(place)
            .w(238.0)
            .px(14.0)
            .py(11.0)
            .gap(7.0)
            .rounded(13.0)
            .border(1, ink.alpha(0.12))
            .bg(card_bg)
            .shadow_md()
            .opacity(shown)
            .offset(0.0, (1.0 - shown) * 5.0)
            .children(|ui| {
                // Header: glowing status indicator + title | bold tabular percentage
                ui.row().w_fill().items_center().children(|ui| {
                    ui.row().gap(6.0).items_center().children(|ui| {
                        let dot_color = match zone {
                            ContextZone::Normal => bar_end,
                            ContextZone::Warning => colors.orange_access,
                            ContextZone::Critical => colors.diff_del,
                        };
                        ui.canvas(10.0, 10.0).passive().paint(move |p| {
                            p.rounded(Rect::new(0.5, 0.5, 9.0, 9.0), 4.5, dot_color.alpha(0.24));
                            p.rounded(Rect::new(2.5, 2.5, 5.0, 5.0), 2.5, dot_color);
                        });
                        ui.text("上下文窗口")
                            .text_size(11.5)
                            .text_color(ink.alpha(0.72))
                            .no_shrink();
                    });
                    ui.spacer();
                    ui.text(&pct_label)
                        .mono()
                        .text_size(15.0)
                        .font_semibold()
                        .text_color(badge_ink)
                        .no_shrink();
                });

                // Luminous progress bar + token runway caption
                ui.column().w_fill().gap(5.0).children(|ui| {
                    let has_usage = used > 0;
                    let warn_crossed = zone != ContextZone::Normal;
                    let warn_color = colors.orange_access;
                    ui.canvas(Sizing::FILL, 14.0).passive().paint(move |p| {
                        let (w, h) = p.size();
                        if w <= 4.0 {
                            return;
                        }
                        let bar_h = 6.0;
                        let bar_y = (h - bar_h) * 0.5;
                        let r = bar_h * 0.5;

                        // Recessed dark glass track
                        p.rounded(Rect::new(0.0, bar_y, w, bar_h), r, ink.alpha(0.11));

                        // Subtle 25% / 50% / 75% precision scale ticks inside track
                        for tick in [0.25_f32, 0.50, 0.75] {
                            let tx = (w * tick).round();
                            p.rect(
                                Rect::new(tx, bar_y + 1.5, 1.0, bar_h - 3.0),
                                ink.alpha(0.14),
                            );
                        }

                        // Luminous gradient fill bar
                        let target_w = w * bar_fill.clamp(0.0, 1.0);
                        let fill_w = if has_usage {
                            target_w.max(bar_h).min(w)
                        } else {
                            0.0
                        };
                        if fill_w > 0.5 {
                            // Soft ambient outer glow behind active fill
                            p.rounded(
                                Rect::new(-1.0, bar_y - 2.0, (fill_w + 2.0).min(w + 2.0), bar_h + 4.0),
                                r + 2.0,
                                bar_end.alpha(0.18),
                            );
                            // Base rounded capsule in start color
                            p.rounded(Rect::new(0.0, bar_y, fill_w, bar_h), r, bar_start);
                            // Silky horizontal gradient sweep strictly inside the pill silhouette
                            if fill_w > bar_h + 1.0 {
                                let steps = 14_usize;
                                let span = fill_w - bar_h;
                                for i in 1..=steps {
                                    let u = i as f32 / steps as f32;
                                    let lx = u * span;
                                    p.rounded(
                                        Rect::new(lx, bar_y, fill_w - lx, bar_h),
                                        r,
                                        bar_end.alpha(0.12),
                                    );
                                }
                            }
                            // Subtle glass top highlight sheen
                            if fill_w > bar_h + 4.0 {
                                p.rounded(
                                    Rect::new(r, bar_y + 0.9, fill_w - bar_h, 1.1),
                                    0.55,
                                    ink.alpha(0.24),
                                );
                            }
                            // Crisp specular dot at the leading edge
                            if fill_w >= 8.0 {
                                p.rounded(
                                    Rect::new(fill_w - 4.4, bar_y + 1.6, 2.8, 2.8),
                                    1.4,
                                    ink.alpha(0.78),
                                );
                            }
                        }

                        // Auto-compaction threshold needle
                        if let Some(tr) = threshold_ratio {
                            let mx = (w * tr).clamp(3.0, w - 3.0);
                            let needle = if warn_crossed {
                                warn_color.alpha(0.95)
                            } else {
                                ink.alpha(0.52)
                            };
                            p.rounded(Rect::new(mx - 0.75, 1.0, 1.5, h - 2.0), 0.75, needle);
                        }
                    });

                    // Used / Total left | Remaining or status right
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.row().items_center().children(|ui| {
                            ui.text(compact_tokens(used))
                                .mono()
                                .text_size(11.5)
                                .font_medium()
                                .text_color(ink.alpha(0.94))
                                .no_shrink();
                            ui.text(format!(" / {}", compact_tokens(total)))
                                .mono()
                                .text_size(11.5)
                                .text_color(ink.alpha(0.46))
                                .no_shrink();
                        });
                        ui.spacer();
                        let (right_text, right_color) = match zone {
                            ContextZone::Critical => ("即将满载".into(), colors.diff_del),
                            ContextZone::Warning if threshold.is_some() => {
                                ("接近自动压缩".into(), colors.orange_access)
                            }
                            ContextZone::Warning => (
                                format!("剩余 {}", compact_tokens(remaining)),
                                colors.orange_access,
                            ),
                            ContextZone::Normal => (
                                format!("剩余 {}", compact_tokens(remaining)),
                                ink.alpha(0.56),
                            ),
                        };
                        ui.text(right_text)
                            .mono()
                            .text_size(11.0)
                            .text_color(right_color)
                            .no_shrink();
                    });
                });

                // Telemetry footer rows
                if threshold.is_some() || session.has_any() {
                    ui.column().w_fill().gap(4.0).children(|ui| {
                        ui.row().w_fill().pb(3.0).children(|ui| {
                            ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
                                p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), ink.alpha(0.10));
                            });
                        });
                        if let Some(t) = threshold {
                            let t_pct = ((t as f64 / total as f64) * 100.0).round() as u32;
                            ring_row(
                                ui,
                                "自动压缩",
                                &format!("{} ({t_pct}%)", compact_tokens(t)),
                                ink,
                            );
                        }
                        if session.input > 0 || session.output > 0 {
                            ring_row(
                                ui,
                                "本次会话",
                                &format!(
                                    "入 {} · 出 {}",
                                    compact_tokens(session.input),
                                    compact_tokens(session.output)
                                ),
                                ink,
                            );
                        }
                        if let Some(pct) = session.cache_hit_percent() {
                            cache_hit_row(ui, pct, colors.diff_add, ink);
                        }
                        if let Some(tps) = session.avg_tps {
                            ring_row(ui, "平均速度", &format_tps(tps), ink);
                        }
                    });
                }
            });
    }
}

fn ring_row(ui: &mut Ui<'_>, label: &str, value: &str, ink: Color) {
    ui.row().w_fill().gap(10.0).items_center().children(|ui| {
        ui.text(label)
            .text_size(11.5)
            .text_color(ink.alpha(0.62))
            .no_shrink();
        ui.spacer();
        ui.text(value)
            .mono()
            .text_size(11.5)
            .font_medium()
            .text_color(ink.alpha(0.92))
            .no_shrink();
    });
}

fn cache_hit_row(ui: &mut Ui<'_>, pct: u32, bar_color: Color, ink: Color) {
    let ratio = (pct as f32 / 100.0).clamp(0.0, 1.0);
    ui.row().w_fill().gap(10.0).items_center().children(|ui| {
        ui.text("缓存命中")
            .text_size(11.5)
            .text_color(ink.alpha(0.62))
            .no_shrink();
        ui.spacer();
        ui.row().gap(6.0).items_center().children(|ui| {
            ui.canvas(32.0, 6.0).passive().paint(move |p| {
                p.rounded(Rect::new(0.0, 1.0, 32.0, 4.0), 2.0, ink.alpha(0.12));
                let fw = (32.0 * ratio).max(4.0).min(32.0);
                p.rounded(Rect::new(0.0, 1.0, fw, 4.0), 2.0, bar_color.alpha(0.88));
            });
            ui.text(format!("{pct}%"))
                .mono()
                .text_size(11.5)
                .font_medium()
                .text_color(ink.alpha(0.92))
                .no_shrink();
        });
    });
}

pub(crate) fn format_percent(used: u64, total: u64) -> String {
    if used == 0 || total == 0 {
        return "0%".into();
    }
    let ratio = used as f64 / total as f64;
    if ratio < 0.01 {
        "<1%".into()
    } else {
        format!("{}%", (ratio * 100.0).round().clamp(1.0, 100.0) as u32)
    }
}

pub(crate) fn compact_tokens(n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
    if n >= 1_000_000 {
        let m = n as f64 / 1_000_000.0;
        let precise = format!("{m:.2}");
        format!("{}M", precise.trim_end_matches('0').trim_end_matches('.'))
    } else if n >= 10_000 {
        format!("{}k", (n as f64 / 1000.0).round() as u64)
    } else if n >= 1_000 {
        format!(
            "{}k",
            format!("{:.1}", n as f64 / 1000.0).trim_end_matches(".0")
        )
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        chat_ui::{
            token_metrics::RoundTiming,
            types::MessageUsage,
        },
        context_window::Policy,
    };

    #[test]
    fn percent_and_zone_thresholds_behave_accurately() {
        assert_eq!(format_percent(0, 200_000), "0%");
        assert_eq!(format_percent(205, 200_000), "<1%");
        assert_eq!(format_percent(64_200, 200_000), "32%");
        assert_eq!(format_percent(200_000, 200_000), "100%");

        assert_eq!(
            ContextZone::from_usage(64_200, 200_000, Some(160_000)),
            ContextZone::Normal
        );
        assert_eq!(
            ContextZone::from_usage(165_000, 200_000, Some(160_000)),
            ContextZone::Warning
        );
        assert_eq!(
            ContextZone::from_usage(192_000, 200_000, Some(160_000)),
            ContextZone::Critical
        );
    }

    #[test]
    #[ignore = "captures context ring progress card previews into PIAZZA_RING_PREVIEW"]
    fn capture_context_ring_previews() {
        let dir = std::path::PathBuf::from(
            std::env::var("PIAZZA_RING_PREVIEW").expect("PIAZZA_RING_PREVIEW"),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let save_png = |path: std::path::PathBuf, target: &cpui::Offscreen| {
            let f = target.snapshot();
            let mut file = std::fs::File::create(path).unwrap();
            let mut enc = png::Encoder::new(&mut file, f.width, f.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let mut rgba = Vec::with_capacity(f.pixels.len() * 4);
            for p in &f.pixels {
                rgba.extend_from_slice(&[
                    ((p >> 16) & 0xff) as u8,
                    ((p >> 8) & 0xff) as u8,
                    (p & 0xff) as u8,
                    ((p >> 24) & 0xff) as u8,
                ]);
            }
            w.write_image_data(&rgba).unwrap();
        };

        let cases = [
            ("mid-light", false, 84_600_u64, Some(40_000_u64)),
            ("mid-dark", true, 84_600_u64, Some(40_000_u64)),
            ("warn-light", false, 168_400_u64, Some(40_000_u64)),
            ("crit-dark", true, 193_800_u64, Some(40_000_u64)),
        ];

        for (tag, dark, used_tokens, reserve) in cases {
            let mut app = crate::visual::Preview(crate::visual_fixture::fixture(true));
            app.0.chat.context_usage = Some((used_tokens, 200_000));
            if let Some(reserve_tokens) = reserve {
                app.0.chat.context_policy = Some(Policy {
                    provider: "anthropic".into(),
                    model_id: "sonnet-4.6".into(),
                    context_window: 200_000,
                    enabled: true,
                    reserve_tokens,
                });
            }
            let last = app
                .0
                .chat
                .messages
                .iter_mut()
                .rev()
                .find(|m| m.role == "assistant")
                .expect("assistant msg");
            last.timestamp = Some(1_764_585_600_000);
            last.usage = Some(MessageUsage {
                input: 12_400,
                output: 3_600,
                cache_read: 58_600,
                cache_write: 0,
                reasoning: 920,
            });
            app.0.chat.ui.round_timings.insert(
                1_764_585_600_000,
                RoundTiming {
                    ttft_ms: Some(680),
                    gen_ms: Some(52_900),
                },
            );
            app.0.chat.ui.live_speed.last_tps = Some(68.1);

            let mut ctx = cpui::Context::new(cpui::Theme {
                motion: 0.0,
                ..crate::skin::theme(dark)
            });
            ctx.set_locale(cpui::Locale::zh_cn());
            let mut target = cpui::Offscreen::new(1100.0, 760.0, 2.0).unwrap();
            for _ in 0..4 {
                ctx.frame(&mut target, &mut app);
            }
            let picker_bounds = ctx
                .accessibility()
                .nodes
                .iter()
                .find_map(|(_, n)| {
                    n.value()
                        .or_else(|| n.label())
                        .filter(|t| t.contains("Sonnet"))
                        .and_then(|_| n.bounds())
                })
                .expect("model picker");
            ctx.input.pointer = Some((
                (picker_bounds.x0 - 20.0) as f32,
                ((picker_bounds.y0 + picker_bounds.y1) / 2.0) as f32,
            ));
            for _ in 0..4 {
                ctx.frame(&mut target, &mut app);
            }
            save_png(dir.join(format!("ring-{tag}.png")), &target);
        }
    }
}
