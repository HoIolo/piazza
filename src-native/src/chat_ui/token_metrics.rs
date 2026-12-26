use std::{collections::HashMap, time::Instant};

use super::{
    exchange::Exchange,
    format::parse_iso_ms,
    types::{Message, MessageUsage},
};
use crate::{chat::Chat, composer_ring::compact_tokens};

const MIN_LIVE_ELAPSED_SECS: f64 = 0.25;
const MIN_LIVE_TOKENS: f64 = 3.0;
const MIN_GEN_MS: u64 = 50;
const MAX_FALLBACK_GEN_MS: u64 = 30 * 60 * 1000;
const MAX_SANE_TPS: f32 = 5_000.0;
const MAX_STORED_TIMINGS: usize = 200;

/// Live per-round streaming speed & TTFT tracker.
#[derive(Default)]
pub struct LiveSpeed {
    round_started_at: Option<Instant>,
    first_token_at: Option<Instant>,
    est_tokens: f64,
    smoothed_tps: Option<f32>,
    pub last_tps: Option<f32>,
}

impl LiveSpeed {
    pub fn begin_round(&mut self) {
        self.round_started_at = Some(Instant::now());
        self.first_token_at = None;
        self.est_tokens = 0.0;
        self.smoothed_tps = None;
    }

    pub fn on_delta(&mut self, delta: &str) {
        if delta.is_empty() {
            return;
        }
        let now = Instant::now();
        let started = *self.round_started_at.get_or_insert(now);
        let first = *self.first_token_at.get_or_insert(now);
        self.est_tokens += estimate_tokens(delta);
        let gen_secs = now.saturating_duration_since(first).as_secs_f64();
        let total_secs = now.saturating_duration_since(started).as_secs_f64();
        let denom = if gen_secs >= MIN_LIVE_ELAPSED_SECS {
            gen_secs
        } else if total_secs >= MIN_LIVE_ELAPSED_SECS {
            total_secs
        } else {
            return;
        };
        if self.est_tokens < MIN_LIVE_TOKENS {
            return;
        }
        let raw = (self.est_tokens / denom) as f32;
        if raw.is_finite() && raw > 0.5 && raw <= MAX_SANE_TPS {
            self.smoothed_tps = Some(match self.smoothed_tps {
                Some(prev) => prev * 0.72 + raw * 0.28,
                None => raw,
            });
        }
    }

    pub fn finish_round(&mut self, actual_output: Option<u64>) -> RoundTiming {
        let now = Instant::now();
        let ttft_ms = self
            .round_started_at
            .zip(self.first_token_at)
            .map(|(s, f)| f.saturating_duration_since(s).as_millis() as u64);
        let gen_origin = self.first_token_at.or(self.round_started_at);
        let gen_ms = gen_origin
            .map(|start| now.saturating_duration_since(start).as_millis() as u64)
            .filter(|&ms| ms >= MIN_GEN_MS);
        let measured = actual_output
            .filter(|&out| out > 0)
            .zip(gen_ms)
            .map(|(out, ms)| out as f32 / (ms as f32 / 1000.0))
            .filter(|&tps| tps.is_finite() && tps > 0.5 && tps <= MAX_SANE_TPS)
            .or(self.smoothed_tps);
        if let Some(tps) = measured {
            self.last_tps = Some(tps);
        }
        self.clear_live();
        RoundTiming { ttft_ms, gen_ms }
    }

    pub fn clear_live(&mut self) {
        self.round_started_at = None;
        self.first_token_at = None;
        self.est_tokens = 0.0;
        self.smoothed_tps = None;
    }

    pub fn current_tps(&self) -> Option<f32> {
        self.smoothed_tps.filter(|&v| v > 0.5 && v <= MAX_SANE_TPS)
    }
}

/// Measured client-side timing for a single assistant round, keyed by `Message::timestamp`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoundTiming {
    pub ttft_ms: Option<u64>,
    pub gen_ms: Option<u64>,
}

/// Aggregated token & speed metrics across all assistant rounds in one exchange.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TurnTokenSummary {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub reasoning: u64,
    pub ttft_ms: Option<u64>,
    pub gen_ms: Option<u64>,
}

impl TurnTokenSummary {
    pub fn summarize_exchange(
        ex: &Exchange,
        timings: &HashMap<u64, RoundTiming>,
    ) -> Option<Self> {
        let mut out = Self::default();
        let mut gen_sum = 0u64;
        let mut seen_ts: Vec<u64> = Vec::new();
        for msg in ex.intermediate.iter().chain(ex.final_msg.iter()) {
            if msg.role != "assistant" {
                continue;
            }
            if let Some(u) = msg.usage {
                out.input = out
                    .input
                    .saturating_add(u.input)
                    .saturating_add(u.cache_read)
                    .saturating_add(u.cache_write);
                out.output = out.output.saturating_add(u.output);
                out.cache_read = out.cache_read.saturating_add(u.cache_read);
                out.reasoning = out.reasoning.saturating_add(u.reasoning);
            }
            let primary_ts = msg.timestamp;
            let primary_new = primary_ts.is_none_or(|ts| !seen_ts.contains(&ts));
            if primary_new {
                if let Some(ts) = primary_ts {
                    seen_ts.push(ts);
                }
                if let Some(timing) = round_timing_for(msg, timings) {
                    if out.ttft_ms.is_none() {
                        out.ttft_ms = timing.ttft_ms;
                    }
                    if let Some(ms) = timing.gen_ms {
                        gen_sum = gen_sum.saturating_add(ms);
                    }
                }
            }
            for &ts in &msg.merged_timestamps {
                if seen_ts.contains(&ts) {
                    continue;
                }
                seen_ts.push(ts);
                if let Some(&timing) = timings.get(&ts) {
                    if out.ttft_ms.is_none() {
                        out.ttft_ms = timing.ttft_ms;
                    }
                    if let Some(ms) = timing.gen_ms {
                        gen_sum = gen_sum.saturating_add(ms);
                    }
                }
            }
        }
        if gen_sum >= MIN_GEN_MS {
            out.gen_ms = Some(gen_sum);
        }
        (out.output > 0 || out.input > 0).then_some(out)
    }

    pub fn tps(&self) -> Option<f32> {
        let ms = self.gen_ms.filter(|&ms| ms >= MIN_GEN_MS)?;
        if self.output == 0 {
            return None;
        }
        let tps = self.output as f32 / (ms as f32 / 1000.0);
        (tps.is_finite() && tps > 0.5 && tps <= MAX_SANE_TPS).then_some(tps)
    }

    pub fn cache_hit_percent(&self) -> Option<u32> {
        if self.cache_read == 0 || self.input == 0 {
            return None;
        }
        Some(((self.cache_read as f64 / self.input as f64) * 100.0).round().clamp(1.0, 100.0) as u32)
    }

    pub fn compact_label(&self) -> String {
        match (self.tps(), self.output) {
            (Some(tps), out) if out > 0 => format!("{} · {}", format_tps(tps), compact_tokens(out)),
            (_, out) if out > 0 => format!("{} tokens", compact_tokens(out)),
            _ => format!("{} tokens", compact_tokens(self.input)),
        }
    }
}

/// Cumulative session usage breakdown for the composer context ring hover card.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SessionTokenSummary {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub avg_tps: Option<f32>,
}

impl SessionTokenSummary {
    pub fn from_chat(chat: &Chat) -> Self {
        let mut s = Self::default();
        let mut timed_output = 0u64;
        let mut timed_gen_ms = 0u64;
        let mut seen_ts: Vec<u64> = Vec::new();

        for msg in chat.messages.iter().chain(chat.ui.live_rounds.iter()) {
            if msg.role != "assistant" {
                continue;
            }
            let msg_output = if let Some(u) = msg.usage {
                s.input = s
                    .input
                    .saturating_add(u.input)
                    .saturating_add(u.cache_read)
                    .saturating_add(u.cache_write);
                s.output = s.output.saturating_add(u.output);
                s.cache_read = s.cache_read.saturating_add(u.cache_read);
                u.output
            } else {
                0
            };
            let mut round_ms = 0u64;
            let primary_ts = msg.timestamp;
            if primary_ts.is_none_or(|ts| !seen_ts.contains(&ts)) {
                if let Some(ts) = primary_ts {
                    seen_ts.push(ts);
                }
                if let Some(ms) = round_timing_for(msg, &chat.ui.round_timings).and_then(|t| t.gen_ms)
                {
                    round_ms = round_ms.saturating_add(ms);
                }
            }
            for &ts in &msg.merged_timestamps {
                if seen_ts.contains(&ts) {
                    continue;
                }
                seen_ts.push(ts);
                if let Some(ms) = chat.ui.round_timings.get(&ts).and_then(|t| t.gen_ms) {
                    round_ms = round_ms.saturating_add(ms);
                }
            }
            if msg_output > 0 && round_ms >= MIN_GEN_MS {
                timed_output = timed_output.saturating_add(msg_output);
                timed_gen_ms = timed_gen_ms.saturating_add(round_ms);
            }
        }

        let session_avg = if timed_output > 0 && timed_gen_ms >= MIN_GEN_MS {
            let tps = timed_output as f32 / (timed_gen_ms as f32 / 1000.0);
            (tps.is_finite() && tps > 0.5 && tps <= MAX_SANE_TPS).then_some(tps)
        } else {
            None
        };
        s.avg_tps = session_avg.or_else(|| {
            chat.ui
                .live_speed
                .current_tps()
                .or(chat.ui.live_speed.last_tps)
        });
        s
    }

    pub fn has_any(&self) -> bool {
        self.input > 0 || self.output > 0 || self.avg_tps.is_some()
    }

    pub fn cache_hit_percent(&self) -> Option<u32> {
        if self.cache_read == 0 || self.input == 0 {
            return None;
        }
        Some(((self.cache_read as f64 / self.input as f64) * 100.0).round().clamp(1.0, 100.0) as u32)
    }
}

pub fn record_timing(map: &mut HashMap<u64, RoundTiming>, ts: u64, timing: RoundTiming) {
    if timing.ttft_ms.is_none() && timing.gen_ms.is_none() {
        return;
    }
    if map.len() >= MAX_STORED_TIMINGS
        && let Some(&oldest) = map.keys().min()
    {
        map.remove(&oldest);
    }
    map.insert(ts, timing);
}

pub fn merge_usage(a: Option<MessageUsage>, b: Option<MessageUsage>) -> Option<MessageUsage> {
    match (a, b) {
        (Some(x), Some(y)) => Some(MessageUsage {
            input: x.input.saturating_add(y.input),
            output: x.output.saturating_add(y.output),
            cache_read: x.cache_read.saturating_add(y.cache_read),
            cache_write: x.cache_write.saturating_add(y.cache_write),
            reasoning: x.reasoning.saturating_add(y.reasoning),
        }),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

fn round_timing_for(msg: &Message, timings: &HashMap<u64, RoundTiming>) -> Option<RoundTiming> {
    if let Some(ts) = msg.timestamp
        && let Some(&t) = timings.get(&ts)
    {
        return Some(t);
    }
    let start = msg.timestamp?;
    let end = msg.completed_at.as_deref().and_then(parse_iso_ms)?;
    let diff = end.checked_sub(start)?;
    (diff >= MIN_GEN_MS && diff <= MAX_FALLBACK_GEN_MS).then_some(RoundTiming {
        ttft_ms: None,
        gen_ms: Some(diff),
    })
}

/// CJK-aware lightweight BPE token estimator for smooth real-time streaming speed display.
pub fn estimate_tokens(text: &str) -> f64 {
    let mut est = 0.0;
    for ch in text.chars() {
        if ch.is_ascii() {
            est += 0.25;
        } else {
            est += 0.75;
        }
    }
    est
}

pub fn format_tps(tps: f32) -> String {
    if tps >= 100.0 {
        format!("{:.0} tok/s", tps)
    } else {
        format!("{:.1} tok/s", tps)
    }
}

pub fn format_ttft(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms}ms")
    } else {
        format!("{:.1}s", ms as f64 / 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::types::Message;

    #[test]
    fn estimate_tokens_handles_ascii_and_cjk_realistically() {
        assert!((estimate_tokens("hello world!") - 3.0).abs() < 0.01);
        assert!((estimate_tokens("你好世界") - 3.0).abs() < 0.01);
    }

    #[test]
    fn summarize_exchange_aggregates_rounds_and_prefers_live_timings() {
        let m1 = Message {
            role: "assistant".into(),
            timestamp: Some(1_000),
            usage: Some(MessageUsage {
                input: 500,
                output: 120,
                cache_read: 1_500,
                cache_write: 0,
                reasoning: 40,
            }),
            ..Message::default()
        };
        let m2 = Message {
            role: "assistant".into(),
            timestamp: Some(5_000),
            usage: Some(MessageUsage {
                input: 200,
                output: 280,
                cache_read: 1_800,
                cache_write: 0,
                reasoning: 60,
            }),
            ..Message::default()
        };
        let ex = Exchange {
            intermediate: vec![m1],
            final_msg: Some(m2),
            ..Exchange::default()
        };
        let mut timings = HashMap::new();
        timings.insert(
            1_000,
            RoundTiming {
                ttft_ms: Some(620),
                gen_ms: Some(2_000),
            },
        );
        timings.insert(
            5_000,
            RoundTiming {
                ttft_ms: Some(400),
                gen_ms: Some(3_000),
            },
        );
        let s = TurnTokenSummary::summarize_exchange(&ex, &timings).unwrap();
        assert_eq!(s.input, 4_000);
        assert_eq!(s.output, 400);
        assert_eq!(s.cache_read, 3_300);
        assert_eq!(s.reasoning, 100);
        assert_eq!(s.ttft_ms, Some(620));
        assert_eq!(s.gen_ms, Some(5_000));
        assert_eq!(s.cache_hit_percent(), Some(83));
        assert_eq!(s.tps().map(format_tps).as_deref(), Some("80.0 tok/s"));
        assert_eq!(s.compact_label(), "80.0 tok/s · 400");
    }

    #[test]
    fn format_helpers_stay_compact_and_readable() {
        assert_eq!(format_tps(54.26), "54.3 tok/s");
        assert_eq!(format_tps(142.8), "143 tok/s");
        assert_eq!(format_ttft(480), "480ms");
        assert_eq!(format_ttft(1350), "1.4s");
    }

    #[test]
    fn session_avg_tps_weights_across_all_timed_rounds_in_conversation() {
        let mut chat = Chat::default();
        chat.messages = vec![
            Message {
                role: "user".into(),
                text: "第一轮".into(),
                timestamp: Some(1_000),
                ..Message::default()
            },
            // Turn 1: 400 tokens over 8s = 50 tok/s
            Message {
                role: "assistant".into(),
                text: "答复1".into(),
                timestamp: Some(1_100),
                usage: Some(MessageUsage {
                    input: 1_000,
                    output: 400,
                    cache_read: 5_000,
                    cache_write: 0,
                    reasoning: 0,
                }),
                ..Message::default()
            },
            Message {
                role: "user".into(),
                text: "第二轮".into(),
                timestamp: Some(10_000),
                ..Message::default()
            },
            // Turn 2: 1200 tokens over 12s = 100 tok/s
            Message {
                role: "assistant".into(),
                text: "答复2".into(),
                timestamp: Some(11_000),
                usage: Some(MessageUsage {
                    input: 1_200,
                    output: 1_200,
                    cache_read: 6_000,
                    cache_write: 0,
                    reasoning: 0,
                }),
                ..Message::default()
            },
            // Untimed historical message must not skew average speed.
            Message {
                role: "assistant".into(),
                text: "历史".into(),
                timestamp: Some(25_000),
                usage: Some(MessageUsage {
                    input: 500,
                    output: 9_999,
                    cache_read: 0,
                    cache_write: 0,
                    reasoning: 0,
                }),
                ..Message::default()
            },
        ];
        chat.ui.round_timings.insert(
            1_100,
            RoundTiming {
                ttft_ms: Some(300),
                gen_ms: Some(8_000),
            },
        );
        chat.ui.round_timings.insert(
            11_000,
            RoundTiming {
                ttft_ms: Some(250),
                gen_ms: Some(12_000),
            },
        );

        let session = SessionTokenSummary::from_chat(&chat);
        // Weighted average across timed rounds: (400 + 1200) / (8s + 12s) = 1600 / 20s = 80.0 tok/s
        assert_eq!(session.avg_tps.map(format_tps).as_deref(), Some("80.0 tok/s"));
        assert_eq!(session.output, 400 + 1_200 + 9_999);
    }

    #[test]
    fn live_speed_and_footer_metrics_render_cleanly_offscreen() {
        let mut app = crate::visual::Preview(crate::visual_fixture::fixture(true));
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
            input: 820,
            output: 1_240,
            cache_read: 3_280,
            cache_write: 0,
            reasoning: 320,
        });
        app.0.chat.ui.round_timings.insert(
            1_764_585_600_000,
            RoundTiming {
                ttft_ms: Some(820),
                gen_ms: Some(19_870),
            },
        );
        app.0.chat.ui.live_speed.last_tps = Some(62.4);

        let mut ctx = cpui::Context::new(cpui::Theme {
            motion: 0.0,
            ..crate::skin::theme(false)
        });
        ctx.set_locale(cpui::Locale::zh_cn());
        let mut target = cpui::Offscreen::new(1100.0, 760.0, 1.0).unwrap();
        for _ in 0..4 {
            ctx.frame(&mut target, &mut app);
        }

        let chip_bounds = ctx
            .accessibility()
            .nodes
            .iter()
            .find_map(|(_, n)| {
                n.value()
                    .or_else(|| n.label())
                    .filter(|t| t.contains("62.4 tok/s") && t.contains("1.2k"))
                    .and_then(|_| n.bounds())
            })
            .expect("expected footer metrics chip '62.4 tok/s · 1.2k'");

        // Hover the metrics chip and assert detailed breakdown appears.
        ctx.input.pointer = Some((
            ((chip_bounds.x0 + chip_bounds.x1) / 2.0) as f32,
            ((chip_bounds.y0 + chip_bounds.y1) / 2.0) as f32,
        ));
        for _ in 0..3 {
            ctx.frame(&mut target, &mut app);
        }
        let labels: Vec<String> = ctx
            .accessibility()
            .nodes
            .iter()
            .filter_map(|(_, n)| n.value().or_else(|| n.label()).map(str::to_owned))
            .collect();
        assert!(
            labels.iter().any(|l| l == "输出速度")
                && labels.iter().any(|l| l == "首字延迟")
                && labels.iter().any(|l| l.contains("缓存 80%")),
            "expected rich hover breakdown card, got: {labels:?}"
        );
    }

    #[test]
    #[ignore = "captures light & dark token metrics previews into PIAZZA_METRICS_PREVIEW"]
    fn capture_token_metrics_previews() {
        let dir = std::path::PathBuf::from(
            std::env::var("PIAZZA_METRICS_PREVIEW").expect("PIAZZA_METRICS_PREVIEW"),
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

        for (tag, dark) in [("light", false), ("dark", true)] {
            let mut app = crate::visual::Preview(crate::visual_fixture::fixture(true));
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
                input: 820,
                output: 1_240,
                cache_read: 3_280,
                cache_write: 0,
                reasoning: 320,
            });
            app.0.chat.ui.round_timings.insert(
                1_764_585_600_000,
                RoundTiming {
                    ttft_ms: Some(820),
                    gen_ms: Some(19_870),
                },
            );
            app.0.chat.ui.live_speed.last_tps = Some(62.4);

            let mut ctx = cpui::Context::new(cpui::Theme {
                motion: 0.0,
                ..crate::skin::theme(dark)
            });
            ctx.set_locale(cpui::Locale::zh_cn());
            let mut target = cpui::Offscreen::new(1100.0, 760.0, 2.0).unwrap();
            for _ in 0..4 {
                ctx.frame(&mut target, &mut app);
            }
            let chip_bounds = ctx
                .accessibility()
                .nodes
                .iter()
                .find_map(|(_, n)| {
                    n.value()
                        .or_else(|| n.label())
                        .filter(|t| t.contains("62.4 tok/s"))
                        .and_then(|_| n.bounds())
                })
                .expect("footer chip");
            ctx.input.pointer = Some((
                ((chip_bounds.x0 + chip_bounds.x1) / 2.0) as f32,
                ((chip_bounds.y0 + chip_bounds.y1) / 2.0) as f32,
            ));
            for _ in 0..3 {
                ctx.frame(&mut target, &mut app);
            }
            save_png(dir.join(format!("token-footer-{tag}.png")), &target);

            // Capture context ring hover card (with session breakdown).
            let picker_bounds = ctx
                .accessibility()
                .nodes
                .iter()
                .find_map(|(_, n)| {
                    n.value()
                        .or_else(|| n.label())
                        .filter(|t| t.contains("Sonnet") || t.contains("Claude") || t.contains("GPT") || t.contains("DeepSeek"))
                        .and_then(|_| n.bounds())
                });
            if let Some(pb) = picker_bounds {
                // Context ring sits immediately left of the model picker button.
                ctx.input.pointer = Some((
                    (pb.x0 - 20.0) as f32,
                    ((pb.y0 + pb.y1) / 2.0) as f32,
                ));
                for _ in 0..3 {
                    ctx.frame(&mut target, &mut app);
                }
                save_png(dir.join(format!("token-ring-{tag}.png")), &target);
            }

            // Also capture live streaming speed in status line!
            app.0.chat.prompt = Some("对比一下两个模型的流式生成速度".into());
            app.0.chat.ui.start_turn();
            app.0.chat.stream = "正在对比流式生成速度与首字延迟，数据实时平滑更新中…".into();
            app.0.chat.ui.push_live_text(&app.0.chat.stream.clone());
            app.0.chat.ui.live_speed.smoothed_tps = Some(78.6);
            ctx.input.pointer = None;
            for _ in 0..3 {
                ctx.frame(&mut target, &mut app);
            }
            save_png(dir.join(format!("token-live-{tag}.png")), &target);
        }
    }

    #[test]
    fn input_caret_breathes_smoothly_when_idle_and_resets_on_typing() {
        use std::time::Duration;

        struct MiniInput {
            text: String,
        }
        impl cpui::App for MiniInput {
            fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
                ui.column().p(24.0).children(|ui| {
                    ui.text_input(&mut self.text)
                        .w(240.0)
                        .placeholder("和 Piazza 说点什么");
                });
            }
        }

        let mut app = MiniInput {
            text: String::new(),
        };
        let mut ctx = cpui::Context::new(crate::skin::theme(false));
        let mut target = cpui::Offscreen::new(320.0, 120.0, 1.0).unwrap();
        let t0 = Instant::now();

        // Click the input at t0 to focus it.
        ctx.input.time = Some(t0);
        ctx.input.pointer = Some((60.0, 40.0));
        ctx.frame(&mut target, &mut app);
        ctx.input.pressed = true;
        ctx.frame(&mut target, &mut app);
        ctx.input.pressed = false;
        let out_solid = ctx.frame(&mut target, &mut app);
        assert!(out_solid.ime, "input should be focused");
        assert!(
            out_solid.wake.is_some(),
            "focused input should schedule a caret breathing wake"
        );
        let solid_pixels = target.snapshot().pixels.clone();

        // Mid fade-out (~580ms): schedules fine fade step and repaints the caret region.
        ctx.input.time = Some(t0 + Duration::from_millis(580));
        let out_fade = ctx.frame(&mut target, &mut app);
        assert!(out_fade.wake.is_some(), "fade-out should schedule next step");
        assert!(out_fade.damaged > 0.0, "caret fade-out should mark damage");

        // Off hold (~800ms): caret completely faded out, pixels differ from solid caret frame.
        ctx.input.time = Some(t0 + Duration::from_millis(800));
        let out_off = ctx.frame(&mut target, &mut app);
        assert!(out_off.wake.is_some(), "off hold should schedule fade-in wake");
        let off_pixels = target.snapshot().pixels.clone();
        assert_ne!(
            solid_pixels, off_pixels,
            "caret pixels should fade out during the breathing off phase"
        );

        // Typing during off phase immediately restores solid caret and resets breathing cycle.
        ctx.input.time = Some(t0 + Duration::from_millis(820));
        ctx.input.text.push('a');
        let out_typed = ctx.frame(&mut target, &mut app);
        assert_eq!(app.text, "a");
        let wake_after_type = out_typed.wake.expect("wake after typing");
        let delay = wake_after_type.saturating_duration_since(t0 + Duration::from_millis(820));
        assert!(
            delay >= Duration::from_millis(400),
            "typing should reset caret to full solid hold (~480ms), got {delay:?}"
        );
    }
}
