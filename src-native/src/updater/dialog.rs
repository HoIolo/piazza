use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Duration;

use cpui::{Align, Color, CursorIcon, IconName, Key, Place, Rect, Sizing, Stroke, Ui};

use super::{ReleaseInfo, UpdatePhase, Updater};
use crate::{
    chat_ui::motion,
    markdown, skin,
    skin_tokens::{motion_factor, px},
    welcome::{
        mascot,
        sprites::{self, Clip},
    },
};

#[derive(Clone, Copy, Default)]
struct MascotState {
    clip: Clip,
    since: Duration,
    hovered: bool,
    mood_key: u8,
}

impl MascotState {
    fn sync_mood(&mut self, mood: u8, now: Duration) {
        if self.mood_key == mood {
            return;
        }
        self.mood_key = mood;
        let next = match mood {
            1 => Clip::Wave,
            2 => Clip::Idle,
            3 => Clip::Hop,
            4 => Clip::Wave,
            _ => Clip::Rest,
        };
        self.clip = next;
        self.since = now;
    }

    fn sample(&mut self, now: Duration, excited: bool) -> (Clip, usize, Duration) {
        let (step, rest) = mascot::timing();
        let elapsed = now.saturating_sub(self.since);
        if self.clip == Clip::Rest {
            let pause = if excited {
                Duration::from_millis(1800)
            } else {
                rest
            };
            if elapsed < pause {
                return (Clip::Rest, 0, pause - elapsed);
            }
            self.clip = if excited { Clip::Wave } else { Clip::Idle };
            self.since = now;
            return (self.clip, 0, step);
        }
        let idx = (elapsed.as_millis() / step.as_millis()) as usize;
        if idx >= self.clip.count() {
            self.clip = Clip::Rest;
            self.since = now;
            return (Clip::Rest, 0, rest);
        }
        (self.clip, idx, step * (idx as u32 + 1) - elapsed)
    }

    fn interact(&mut self, now: Duration, hovered: bool, clicked: bool) -> bool {
        let entered = hovered && !self.hovered;
        self.hovered = hovered;
        if clicked && self.clip != Clip::Hop {
            self.clip = Clip::Hop;
            self.since = now;
            true
        } else if entered && matches!(self.clip, Clip::Rest | Clip::Idle) {
            self.clip = Clip::Wave;
            self.since = now;
            true
        } else {
            false
        }
    }
}

enum ModalAction {
    Dismiss,
    Download,
    CancelDownload,
    SkipVersion,
    InstallRestart,
    RetryCheck,
    OpenGithub(String),
}

pub(super) fn render(updater: &mut Updater, ui: &mut Ui<'_>) {
    let alpha = ui.animate_curve(
        "updater-modal-open",
        f32::from(updater.modal_open),
        motion_factor("dur-base"),
        motion::ease_out,
    );
    if alpha <= 0.005 && !updater.modal_open {
        return;
    }

    let can_dismiss = !matches!(updater.phase, UpdatePhase::Extracting { .. });
    if updater.modal_open && can_dismiss && ui.take_key(Key::Escape) {
        updater.dismiss_modal();
        return;
    }

    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let (win_w, win_h) = ui.window_size();
    let card_w = (win_w - 36.0).clamp(320.0, 456.0);
    let lift_y = 12.0 * (1.0 - alpha);
    let scrim = Color::hex(0x000000).alpha((if dark { 0.56 } else { 0.30 }) * alpha);

    // Layer 1: Full-window scrim + centered flagship mascot update modal card.
    let mut action: Option<ModalAction> = None;
    let mut hero_rect = Rect::new(0.0, 0.0, 0.0, 0.0);
    let mut card_hovered = false;
    let card_bg = colors.popover_bg.alpha(1.0);
    let phase_snapshot = updater.phase.clone();
    let current_ver = updater.current_version();

    let (_, scrim_resp) = ui
        .overlay(Place::Exact(0.0, 0.0))
        .size(win_w, win_h)
        .center()
        .bg(scrim)
        .occludes_native()
        .disabled(!updater.modal_open)
        .children_with_response(|ui| {
            let (_, card_resp) = ui
                .column()
                .w(card_w)
                .rounded(18.0)
                .border(1, colors.popover_border)
                .bg(card_bg)
                .shadow_md()
                .opacity(alpha)
                .offset(0.0, lift_y)
                .children_with_response(|ui| {
                    // Hero illustration canvas (mascot + close button overlay seamlessly on top).
                    hero_rect = paint_hero_stage(ui, &phase_snapshot, card_w - 2.0, dark, colors);

                    // Content section
                    ui.column()
                        .w_fill()
                        .px(22.0)
                        .pt(14.0)
                        .pb(20.0)
                        .gap(14.0)
                        .children(|ui| {
                            render_headline(ui, &phase_snapshot, current_ver, colors);
                            render_body(ui, &phase_snapshot, dark, colors, &mut action);
                            render_footer(ui, &phase_snapshot, colors, &mut action);
                        });
                });
            card_hovered = card_resp.hovered();
        });

    // Layer 2: Live animated 小熊猫栗栗 + top-right close button anchored inside hero stage.
    if hero_rect.w > 1.0 && hero_rect.h > 1.0 {
        ui.overlay(Place::Exact(hero_rect.x, hero_rect.y))
            .size(hero_rect.w, hero_rect.h)
            .opacity(alpha)
            .offset(0.0, lift_y)
            .disabled(!updater.modal_open)
            .children(|ui| {
                let mascot_size = 94.0;
                ui.row()
                    .w(hero_rect.w)
                    .h(hero_rect.h)
                    .center()
                    .children(|ui| {
                        render_mascot(ui, &phase_snapshot, mascot_size, updater.modal_open);
                    });
            });
        if can_dismiss {
            let close_x = hero_rect.x + hero_rect.w - 38.0;
            let close_y = hero_rect.y + 10.0;
            ui.overlay(Place::Exact(close_x, close_y))
                .size(28.0, 28.0)
                .opacity(alpha)
                .offset(0.0, lift_y)
                .disabled(!updater.modal_open)
                .children(|ui| {
                    let (_, btn) = ui
                        .row()
                        .size(28.0, 28.0)
                        .center()
                        .rounded(14.0)
                        .as_button("关闭更新窗口", None)
                        .hover(|s| s.bg(colors.hover))
                        .children_with_response(|ui| {
                            ui.icon(IconName::Close)
                                .size(14)
                                .text_color(colors.secondary)
                                .passive();
                        });
                    if btn.hovered() {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if btn.clicked() {
                        action = Some(ModalAction::Dismiss);
                    }
                });
        }
    }

    if action.is_none() && scrim_resp.clicked() && !card_hovered && can_dismiss {
        action = Some(ModalAction::Dismiss);
    }

    if let Some(act) = action {
        let waker = ui.waker();
        match act {
            ModalAction::Dismiss => updater.dismiss_modal(),
            ModalAction::Download => updater.start_download(&waker),
            ModalAction::CancelDownload => updater.cancel_download(),
            ModalAction::SkipVersion => updater.skip_current_version(),
            ModalAction::InstallRestart => updater.install_and_restart(),
            ModalAction::RetryCheck => updater.check_manual(&waker, true),
            ModalAction::OpenGithub(url) => {
                let _ = open::that_detached(&url);
            }
        }
    }
}

fn paint_hero_stage(
    ui: &mut Ui<'_>,
    phase: &UpdatePhase,
    width: f32,
    dark: bool,
    colors: skin::Palette,
) -> Rect {
    let h = 136.0;
    let animating = ui.theme().motion > 0.0
        && matches!(
            phase,
            UpdatePhase::Checking { .. }
                | UpdatePhase::Downloading { .. }
                | UpdatePhase::Extracting { .. }
        );
    let t = if ui.theme().motion > 0.0 {
        if animating {
            ui.request_repaint();
        }
        ui.elapsed().as_secs_f32()
    } else {
        0.4
    };
    let ring_progress = match phase {
        UpdatePhase::Downloading {
            downloaded, total, ..
        } if *total > 0 => Some((*downloaded as f32 / *total as f32).clamp(0.02, 1.0)),
        UpdatePhase::ReadyToInstall { .. } => Some(1.0),
        _ => None,
    };
    let is_busy = matches!(
        phase,
        UpdatePhase::Checking { .. } | UpdatePhase::Extracting { .. }
    );
    let is_error = matches!(phase, UpdatePhase::Error { .. });
    let is_ready = matches!(phase, UpdatePhase::ReadyToInstall { .. });

    let warm = Color::hex(0xf48c37); // 栗栗's signature warm tangerine
    let teal = Color::hex(0x18b6a4); // 栗栗's signature teal scarf
    let gold = Color::hex(0xfcd34d); // 栗栗's golden star charm
    let accent = if is_error {
        colors.diff_del
    } else if is_ready {
        colors.diff_add
    } else {
        colors.blue
    };

    let resp = ui.canvas(width, h).passive().paint(move |p| {
        let (w, h) = p.size();
        if w <= 2.0 {
            return;
        }
        let cx = w * 0.5;
        let cy = h * 0.52;

        // Soft feathered radial mesh aura (concentric low-alpha layers = smooth Gaussian glow,
        // zero hard Venn-diagram circle edges).
        let glow_scale = if dark { 1.0 } else { 0.85 };
        paint_soft_glow(p, cx - 58.0, cy - 8.0, 124.0, warm, 0.14 * glow_scale);
        paint_soft_glow(p, cx + 62.0, cy - 4.0, 120.0, teal, 0.12 * glow_scale);
        paint_soft_glow(p, cx, cy + 6.0, 96.0, gold, 0.08 * glow_scale);

        // Subtle orbital constellation rings for precision minimalist depth
        p.circle(
            (cx, cy),
            66.0,
            0.8,
            colors.border_strong.alpha(if dark { 0.14 } else { 0.16 }),
        );
        p.circle(
            (cx, cy),
            92.0,
            0.7,
            colors.border_strong.alpha(if dark { 0.08 } else { 0.10 }),
        );

        // Delicate tapered 4-point stars & micro constellations around 栗栗
        let pulse = |shift: f32| 0.55 + 0.45 * (t * 2.1 + shift).sin();
        draw_sparkle(p, cx - 88.0, cy - 22.0, 6.0, gold.alpha((if dark { 0.88 } else { 0.96 }) * pulse(0.0)));
        draw_sparkle(p, cx + 84.0, cy - 26.0, 5.0, teal.alpha((if dark { 0.82 } else { 0.78 }) * pulse(1.7)));
        draw_sparkle(p, cx + 98.0, cy + 16.0, 3.8, warm.alpha((if dark { 0.76 } else { 0.74 }) * pulse(3.1)));
        draw_sparkle(p, cx - 98.0, cy + 18.0, 3.4, accent.alpha((if dark { 0.68 } else { 0.62 }) * pulse(2.4)));
        // Micro ambient starlight dots
        for (dx, dy, r, c) in [
            (-64.0_f32, -38.0_f32, 1.8_f32, warm.alpha(0.45)),
            (62.0, 32.0, 2.0, teal.alpha(0.45)),
            (-118.0, -4.0, 1.6, gold.alpha(0.50)),
            (116.0, -6.0, 1.6, accent.alpha(0.42)),
        ] {
            p.rounded(Rect::new(cx + dx - r, cy + dy - r, r * 2.0, r * 2.0), r, c);
        }

        // Translucent pearl medallion podium directly behind 栗栗
        let pod_r = 46.0;
        paint_soft_glow(p, cx, cy, pod_r + 16.0, warm.mix(accent, 0.45), 0.14);
        let pod_bg = if dark {
            Color::hex(0x282b33).alpha(0.94)
        } else {
            Color::hex(0xffffff).alpha(0.95)
        };
        p.rounded(
            Rect::new(cx - pod_r, cy - pod_r, pod_r * 2.0, pod_r * 2.0),
            pod_r,
            pod_bg,
        );
        p.circle(
            (cx, cy),
            pod_r,
            1.2,
            if dark {
                Color::hex(0xffffff).alpha(0.16)
            } else {
                warm.mix(colors.border_strong, 0.60).alpha(0.58)
            },
        );

        // Orbiting progress / spinner arc on the medallion rim
        let orbit_r = pod_r + 3.5;
        if let Some(ratio) = ring_progress {
            p.strokes(
                &[Stroke::Circle(cx, cy, orbit_r)],
                2.2,
                colors.border_subtle.alpha(0.55),
            );
            let sweep = (TAU * ratio.min(0.999)).max(0.18);
            p.strokes(
                &[Stroke::Arc(cx, cy, orbit_r, -FRAC_PI_2, -FRAC_PI_2 + sweep)],
                2.4,
                accent,
            );
        } else if is_busy {
            let head = t * 2.6 - FRAC_PI_2;
            p.strokes(
                &[Stroke::Circle(cx, cy, orbit_r)],
                2.0,
                colors.border_subtle.alpha(0.45),
            );
            p.strokes(
                &[Stroke::Arc(cx, cy, orbit_r, head - 1.35, head)],
                2.4,
                accent,
            );
        }

        // Smooth bottom blend + hairline divider separating hero banner from body
        p.rect(Rect::new(0.0, h - 1.0, w, 1.0), colors.border_subtle);
    });
    resp.rect()
}

/// Simulates a soft radial Gaussian glow using concentric low-alpha circles.
fn paint_soft_glow(
    p: &mut cpui::Painter<'_>,
    cx: f32,
    cy: f32,
    max_r: f32,
    color: Color,
    peak_alpha: f32,
) {
    const RINGS: usize = 10;
    let step_alpha = peak_alpha / RINGS as f32;
    for i in 1..=RINGS {
        let u = i as f32 / RINGS as f32;
        // Quadratic radius spacing concentrates luminance softly near the center.
        let r = max_r * (0.28 + 0.72 * u * u);
        p.rounded(
            Rect::new(cx - r, cy - r, r * 2.0, r * 2.0),
            r,
            color.alpha(step_alpha * (1.25 - 0.5 * u)),
        );
    }
}

/// Draws a delicate tapered 4-point star (`✦`) rather than a blunt `+` cross.
fn draw_sparkle(p: &mut cpui::Painter<'_>, cx: f32, cy: f32, arm: f32, color: Color) {
    let outer = [
        Stroke::Line(cx - arm, cy, cx + arm, cy),
        Stroke::Line(cx, cy - arm, cx, cy + arm),
    ];
    p.strokes(&outer, 0.9, color.alpha(color.a * 0.78));
    let mid = arm * 0.52;
    let inner = [
        Stroke::Line(cx - mid, cy, cx + mid, cy),
        Stroke::Line(cx, cy - mid, cx, cy + mid),
    ];
    p.strokes(&inner, (arm * 0.36).max(1.6), color);
    let core = (arm * 0.34).max(1.3);
    p.rounded(
        Rect::new(cx - core, cy - core, core * 2.0, core * 2.0),
        core,
        color,
    );
}

fn render_mascot(ui: &mut Ui<'_>, phase: &UpdatePhase, size: f32, open: bool) {
    let now = ui.elapsed();
    let moving = open && ui.theme().motion > 0.0;
    let mood_key = match phase {
        UpdatePhase::Available(_) => 1,
        UpdatePhase::Checking { .. }
        | UpdatePhase::Downloading { .. }
        | UpdatePhase::Extracting { .. } => 2,
        UpdatePhase::ReadyToInstall { .. } => 3,
        UpdatePhase::UpToDate { .. } => 4,
        _ => 0,
    };
    let excited = matches!(
        phase,
        UpdatePhase::Available(_) | UpdatePhase::ReadyToInstall { .. }
    );

    let mut state = MascotState {
        since: now,
        ..MascotState::default()
    };
    if moving {
        state = ui.local("updater-mascot", || state);
    }
    state.sync_mood(mood_key, now);
    let (clip, index, delay) = if moving {
        state.sample(now, excited)
    } else {
        (Clip::Rest, 0, mascot::timing().1)
    };
    let pixels = (size * ui.scale()).round().clamp(1.0, 220.0) as usize;
    let Some(image) = sprites::panda_frame(clip, index, pixels) else {
        return;
    };
    if !moving {
        ui.image(&image)
            .size(size, size)
            .alt("小熊猫栗栗")
            .passive();
        return;
    }
    let (_, hit) = ui
        .row()
        .size(size, size)
        .rounded(px("r-pill"))
        .as_button("和小熊猫栗栗打招呼", None)
        .children_with_response(|ui| {
            ui.image(&image).size(size, size).passive();
        });
    if hit.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let started = state.interact(now, hit.hovered(), hit.clicked());
    ui.local_mut("updater-mascot", MascotState::default, |s| *s = state);
    ui.request_repaint_after(if started { mascot::timing().0 } else { delay });
}

fn render_headline(
    ui: &mut Ui<'_>,
    phase: &UpdatePhase,
    current_ver: &str,
    colors: skin::Palette,
) {
    let (headline, release): (&str, Option<&ReleaseInfo>) = match phase {
        UpdatePhase::Checking { .. } => ("栗栗正在检查最新版本…", None),
        UpdatePhase::UpToDate { .. } => ("Piazza 已是最新版本", None),
        UpdatePhase::Available(info) => ("发现新版本 Piazza", Some(info)),
        UpdatePhase::Downloading { info, .. } => ("正在下载新版本", Some(info)),
        UpdatePhase::Extracting { info } => ("正在解压并校验安装包…", Some(info)),
        UpdatePhase::ReadyToInstall { info, .. } => ("新版本已准备就绪", Some(info)),
        UpdatePhase::Error { info, .. } => ("更新遇到一点问题", info.as_ref()),
        UpdatePhase::Idle => ("检查更新", None),
    };

    ui.column()
        .w_fill()
        .items_center()
        .gap(8.0)
        .children(|ui| {
            ui.text(headline)
                .text_size(17.5)
                .font_semibold()
                .text_color(colors.primary)
                .text_align(Align::Center);

            if let Some(info) = release {
                // Sleek version transition pill: [ v0.5.0 ] -> [ v0.6.0 ]
                ui.row().gap(8.0).items_center().children(|ui| {
                    ui.row()
                        .px(9.0)
                        .py(3.0)
                        .rounded(999.0)
                        .bg(colors.hover)
                        .border(1, colors.border_subtle)
                        .children(|ui| {
                            ui.text(format!("v{current_ver}"))
                                .mono()
                                .text_size(12.0)
                                .text_color(colors.secondary)
                                .no_shrink();
                        });
                    ui.text("→")
                        .text_size(12.5)
                        .text_color(colors.tertiary)
                        .no_shrink();
                    let new_accent = if matches!(phase, UpdatePhase::ReadyToInstall { .. }) {
                        colors.diff_add
                    } else {
                        colors.blue
                    };
                    ui.row()
                        .px(10.0)
                        .py(3.0)
                        .rounded(999.0)
                        .bg(new_accent.alpha(0.13))
                        .border(1, new_accent.alpha(0.32))
                        .children(|ui| {
                            ui.text(format!("v{}", info.version))
                                .mono()
                                .text_size(12.0)
                                .font_semibold()
                                .text_color(new_accent)
                                .no_shrink();
                        });
                });

                let meta = release_meta_line(info);
                if !meta.is_empty() {
                    ui.text(meta)
                        .mono()
                        .text_size(11.5)
                        .text_color(colors.tertiary)
                        .text_align(Align::Center);
                }
            } else if matches!(phase, UpdatePhase::UpToDate { .. }) {
                ui.row()
                    .px(10.0)
                    .py(3.0)
                    .rounded(999.0)
                    .bg(colors.diff_add.alpha(0.13))
                    .border(1, colors.diff_add.alpha(0.30))
                    .children(|ui| {
                        ui.text(format!("当前版本 v{current_ver}"))
                            .mono()
                            .text_size(12.0)
                            .font_medium()
                            .text_color(colors.diff_add);
                    });
            }
        });
}

fn render_body(
    ui: &mut Ui<'_>,
    phase: &UpdatePhase,
    dark: bool,
    colors: skin::Palette,
    action: &mut Option<ModalAction>,
) {
    match phase {
        UpdatePhase::Checking { .. } => {
            ui.column().w_fill().items_center().py(6.0).children(|ui| {
                ui.text("正在连接 GitHub Releases 获取最新发行信息，请稍候…")
                    .text_size(13.0)
                    .text_color(colors.secondary)
                    .text_align(Align::Center);
            });
        }
        UpdatePhase::UpToDate { .. } => {
            ui.column().w_fill().items_center().py(4.0).children(|ui| {
                ui.text("你正在使用的是最新的 Piazza 原生客户端，所有新特性都已就位。")
                    .text_size(13.0)
                    .text_color(colors.secondary)
                    .text_align(Align::Center);
            });
        }
        UpdatePhase::Error { message, .. } => {
            ui.column()
                .w_fill()
                .px(14.0)
                .py(11.0)
                .rounded(12.0)
                .bg(colors.danger_surface)
                .border(1, colors.error.alpha(0.28))
                .children(|ui| {
                    ui.text(message)
                        .text_size(12.5)
                        .text_color(colors.danger_text)
                        .w_fill();
                });
        }
        UpdatePhase::Available(info)
        | UpdatePhase::Downloading { info, .. }
        | UpdatePhase::Extracting { info }
        | UpdatePhase::ReadyToInstall { info, .. } => {
            // Release notes Markdown card
            let notes = if info.notes.trim().is_empty() {
                "包含最新功能改进与体验优化，建议更新体验。".to_owned()
            } else {
                info.notes.clone()
            };
            ui.column()
                .w_fill()
                .rounded(12.0)
                .border(1, colors.border_subtle)
                .bg(colors.hover)
                .children(|ui| {
                    // Card header
                    ui.row()
                        .w_fill()
                        .px(14.0)
                        .pt(10.0)
                        .pb(6.0)
                        .items_center()
                        .children(|ui| {
                            ui.text("更新内容")
                                .text_size(12.0)
                                .font_medium()
                                .text_color(colors.secondary);
                            ui.spacer();
                            let (_, link) = ui
                                .row()
                                .gap(4.0)
                                .px(6.0)
                                .py(2.0)
                                .rounded(6.0)
                                .items_center()
                                .as_button("查看完整发行说明", None)
                                .hover(|s| s.bg(colors.hover))
                                .children_with_response(|ui| {
                                    ui.text("完整日志")
                                        .text_size(11.5)
                                        .text_color(colors.blue)
                                        .no_shrink();
                                    ui.icon(IconName::ExternalLink)
                                        .size(11)
                                        .text_color(colors.blue)
                                        .passive();
                                });
                            if link.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if link.clicked() {
                                *action = Some(ModalAction::OpenGithub(info.html_url.clone()));
                            }
                        });
                    // Hairline
                    ui.row().w_fill().px(14.0).children(|ui| {
                        ui.canvas(Sizing::FILL, 1.0).passive().paint(move |p| {
                            p.rect(Rect::new(0.0, 0.0, p.size().0, 1.0), colors.border_subtle);
                        });
                    });
                    // Scrollable Markdown release notes
                    let max_h = if matches!(
                        phase,
                        UpdatePhase::Downloading { .. } | UpdatePhase::Extracting { .. }
                    ) {
                        134.0
                    } else {
                        194.0
                    };
                    ui.scroll()
                        .w_fill()
                        .max_h(max_h)
                        .px(14.0)
                        .py(10.0)
                        .children(|ui| {
                            ui.column().w_fill().pr(8.0).pb(6.0).children(|ui| {
                                markdown::ui(ui, &notes);
                            });
                        });
                });

            // Luminous download/extract progress section (smooth height reveal)
            let show_progress = matches!(
                phase,
                UpdatePhase::Downloading { .. } | UpdatePhase::Extracting { .. }
            );
            ui.reveal_height("updater-dl-progress", show_progress, motion::ease, |ui| {
                render_progress_card(ui, phase, dark, colors);
            });

            if matches!(phase, UpdatePhase::ReadyToInstall { .. }) {
                ui.row()
                    .w_fill()
                    .px(13.0)
                    .py(9.0)
                    .gap(8.0)
                    .items_center()
                    .rounded(10.0)
                    .bg(colors.diff_add.alpha(if dark { 0.14 } else { 0.10 }))
                    .border(1, colors.diff_add.alpha(0.28))
                    .children(|ui| {
                        ui.icon(IconName::Check)
                            .size(14)
                            .text_color(colors.diff_add)
                            .passive();
                        ui.text("安装包已校验并解压完成，点击下方按钮即可一键重启生效。")
                            .text_size(12.0)
                            .text_color(colors.primary)
                            .w_fill();
                    });
            }
        }
        UpdatePhase::Idle => {}
    }
}

fn render_progress_card(
    ui: &mut Ui<'_>,
    phase: &UpdatePhase,
    dark: bool,
    colors: skin::Palette,
) {
    let (ratio, indeterminate, left_label, right_label) = match phase {
        UpdatePhase::Downloading {
            downloaded,
            total,
            bytes_per_sec,
            ..
        } => {
            let ratio = if *total > 0 {
                (*downloaded as f32 / *total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pct = (ratio * 100.0).round() as u32;
            let size_text = if *total > 0 {
                format!(
                    "{pct}% · {} / {}",
                    format_bytes(*downloaded),
                    format_bytes(*total)
                )
            } else {
                format!("已下载 {}", format_bytes(*downloaded))
            };
            let speed_text = if *bytes_per_sec > 0 {
                format!("{}/s", format_bytes(*bytes_per_sec))
            } else {
                "连接中…".into()
            };
            (ratio, *total == 0, size_text, speed_text)
        }
        UpdatePhase::Extracting { .. } => (
            1.0,
            true,
            "正在解压并校验安装包…".into(),
            "即将完成".into(),
        ),
        _ => (0.0, false, String::new(), String::new()),
    };

    let smooth_ratio = ui.animate_curve(
        "updater-bar-ratio",
        ratio,
        motion_factor("dur-fast"),
        motion::ease,
    );
    let t = if indeterminate && ui.theme().motion > 0.0 {
        ui.request_repaint();
        ui.elapsed().as_secs_f32()
    } else {
        0.35
    };
    let bar_start = colors.blue;
    let bar_end = colors.blue.mix(Color::hex(0x18b6a4), 0.55);
    let track = if dark {
        Color::hex(0xffffff).alpha(0.11)
    } else {
        Color::hex(0x000000).alpha(0.08)
    };
    let white = Color::hex(0xffffff);

    ui.column().w_fill().pt(2.0).gap(6.0).children(|ui| {
        ui.canvas(Sizing::FILL, 14.0).passive().paint(move |p| {
            let (w, h) = p.size();
            if w <= 4.0 {
                return;
            }
            let bar_h = 6.0;
            let bar_y = (h - bar_h) * 0.5;
            let r = bar_h * 0.5;
            p.rounded(Rect::new(0.0, bar_y, w, bar_h), r, track);

            if indeterminate {
                let cycle = (t * 0.72) % 1.0;
                let eased = 0.5 - 0.5 * (cycle * PI).cos();
                let seg_w = w * 0.32;
                let start = (eased * (w + seg_w) - seg_w).clamp(0.0, w);
                let end = (eased * (w + seg_w)).clamp(0.0, w);
                let fw = (end - start).max(0.0);
                if fw > 1.0 {
                    p.rounded(
                        Rect::new(start, bar_y - 2.0, fw, bar_h + 4.0),
                        r + 2.0,
                        bar_end.alpha(0.20),
                    );
                    p.rounded(Rect::new(start, bar_y, fw, bar_h), r, bar_start);
                }
            } else {
                let fill_w = (w * smooth_ratio.clamp(0.0, 1.0)).max(bar_h).min(w);
                p.rounded(
                    Rect::new(-1.0, bar_y - 2.0, (fill_w + 2.0).min(w + 2.0), bar_h + 4.0),
                    r + 2.0,
                    bar_end.alpha(0.20),
                );
                p.rounded(Rect::new(0.0, bar_y, fill_w, bar_h), r, bar_start);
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
                if fill_w > bar_h + 4.0 {
                    p.rounded(
                        Rect::new(r, bar_y + 0.9, fill_w - bar_h, 1.1),
                        0.55,
                        white.alpha(0.28),
                    );
                }
                if fill_w >= 8.0 {
                    p.rounded(
                        Rect::new(fill_w - 4.4, bar_y + 1.6, 2.8, 2.8),
                        1.4,
                        white.alpha(0.82),
                    );
                }
            }
        });

        ui.row().w_fill().items_center().children(|ui| {
            ui.text(&left_label)
                .mono()
                .text_size(11.5)
                .text_color(colors.secondary)
                .no_shrink();
            ui.spacer();
            ui.text(&right_label)
                .mono()
                .text_size(11.5)
                .font_medium()
                .text_color(colors.blue)
                .no_shrink();
        });
    });
}

fn render_footer(
    ui: &mut Ui<'_>,
    phase: &UpdatePhase,
    colors: skin::Palette,
    action: &mut Option<ModalAction>,
) {
    ui.row()
        .w_fill()
        .pt(2.0)
        .gap(8.0)
        .items_center()
        .children(|ui| match phase {
            UpdatePhase::Available(info) => {
                if ghost_link(ui, "跳过此版本", colors) {
                    *action = Some(ModalAction::SkipVersion);
                }
                ui.spacer();
                if ui.button("稍后提醒").outline().small().clicked() {
                    *action = Some(ModalAction::Dismiss);
                }
                if info.asset_url.is_some() {
                    if primary_cta(ui, "立即更新", colors.composer_primary, colors.composer_primary_text) {
                        *action = Some(ModalAction::Download);
                    }
                } else if primary_cta(
                    ui,
                    "前往 GitHub 下载",
                    colors.composer_primary,
                    colors.composer_primary_text,
                ) {
                    *action = Some(ModalAction::OpenGithub(info.html_url.clone()));
                }
            }
            UpdatePhase::Downloading { .. } => {
                if ghost_link(ui, "转到后台下载", colors) {
                    *action = Some(ModalAction::Dismiss);
                }
                ui.spacer();
                if ui.button("取消下载").outline().small().clicked() {
                    *action = Some(ModalAction::CancelDownload);
                }
            }
            UpdatePhase::Extracting { .. } => {
                ui.spacer();
                ui.text("请勿关闭窗口，即将准备就绪…")
                    .text_size(12.0)
                    .text_color(colors.tertiary);
                ui.spacer();
            }
            UpdatePhase::ReadyToInstall { .. } => {
                ui.spacer();
                if ui.button("稍后重启").outline().small().clicked() {
                    *action = Some(ModalAction::Dismiss);
                }
                if primary_cta(
                    ui,
                    "立即重启并更新",
                    colors.composer_primary,
                    colors.composer_primary_text,
                ) {
                    *action = Some(ModalAction::InstallRestart);
                }
            }
            UpdatePhase::UpToDate { .. } => {
                if ghost_link(ui, "查看发行日志", colors) {
                    *action = Some(ModalAction::OpenGithub(
                        "https://github.com/HoIolo/piazza/releases".into(),
                    ));
                }
                ui.spacer();
                if primary_cta(ui, "好的", colors.composer_primary, colors.composer_primary_text) {
                    *action = Some(ModalAction::Dismiss);
                }
            }
            UpdatePhase::Checking { .. } => {
                ui.spacer();
                if ui.button("后台检查").outline().small().clicked() {
                    *action = Some(ModalAction::Dismiss);
                }
            }
            UpdatePhase::Error { info, .. } => {
                let url = info
                    .as_ref()
                    .map(|i| i.html_url.clone())
                    .unwrap_or_else(|| "https://github.com/HoIolo/piazza/releases".into());
                if ghost_link(ui, "前往 GitHub 下载", colors) {
                    *action = Some(ModalAction::OpenGithub(url));
                }
                ui.spacer();
                if ui.button("关闭").outline().small().clicked() {
                    *action = Some(ModalAction::Dismiss);
                }
                let retry_label = if info.is_some() { "重试下载" } else { "重新检查" };
                if primary_cta(ui, retry_label, colors.composer_primary, colors.composer_primary_text) {
                    *action = Some(if info.is_some() {
                        ModalAction::Download
                    } else {
                        ModalAction::RetryCheck
                    });
                }
            }
            UpdatePhase::Idle => {
                ui.spacer();
                if ui.button("关闭").outline().small().clicked() {
                    *action = Some(ModalAction::Dismiss);
                }
            }
        });
}

fn ghost_link(ui: &mut Ui<'_>, label: &str, colors: skin::Palette) -> bool {
    let (_, btn) = ui
        .row()
        .px(8.0)
        .py(5.0)
        .rounded(8.0)
        .items_center()
        .as_button(label, None)
        .hover(|s| s.bg(colors.hover))
        .children_with_response(|ui| {
            ui.text(label)
                .text_size(12.5)
                .text_color(colors.tertiary)
                .no_shrink();
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    btn.clicked()
}

fn primary_cta(ui: &mut Ui<'_>, label: &str, bg: Color, fg: Color) -> bool {
    let (_, btn) = ui
        .row()
        .h(32.0)
        .px(16.0)
        .center()
        .rounded(9.0)
        .bg(bg)
        .as_button(label, None)
        .hover(|s| s.bg(bg.alpha(0.88)))
        .children_with_response(|ui| {
            ui.text(label)
                .text_size(13.0)
                .font_medium()
                .text_color(fg)
                .no_shrink();
        });
    if btn.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    btn.clicked()
}

fn release_meta_line(info: &ReleaseInfo) -> String {
    let mut parts = Vec::new();
    if info.published_at.len() >= 10 {
        let date = &info.published_at[..10];
        let mut split = date.split('-');
        if let (Some(y), Some(m), Some(d)) = (split.next(), split.next(), split.next()) {
            parts.push(format!("{y}年{}月{}日", m.trim_start_matches('0'), d.trim_start_matches('0')));
        }
    }
    if info.asset_size > 0 {
        parts.push(format_bytes(info.asset_size));
    }
    parts.join(" · ")
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}
