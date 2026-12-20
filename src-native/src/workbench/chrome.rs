use std::path::Path;

use cpui::{Color, CursorIcon, Rect, Sizing, Stroke, Ui};

#[allow(dead_code)]
use super::portraits::AgentRole;
use crate::{
    orchestration::{
        domain::{AttentionKind, Mandate, MandateAccess},
        model::TaskStatus,
    },
    skin,
};

/// Four-point starlight emblem echoing Aria's hairpin motif.
pub fn star_emblem(ui: &mut Ui<'_>, size: f32, color: Color) {
    ui.canvas(size, size).passive().paint(move |p| {
        let c = size * 0.5;
        let r = size * 0.44;
        let inner = size * 0.14;
        let w = (size * 0.11).clamp(1.1, 2.0);
        let shapes = [
            Stroke::Line(c, c - r, c + inner, c - inner),
            Stroke::Line(c + inner, c - inner, c + r, c),
            Stroke::Line(c + r, c, c + inner, c + inner),
            Stroke::Line(c + inner, c + inner, c, c + r),
            Stroke::Line(c, c + r, c - inner, c + inner),
            Stroke::Line(c - inner, c + inner, c - r, c),
            Stroke::Line(c - r, c, c - inner, c - inner),
            Stroke::Line(c - inner, c - inner, c, c - r),
        ];
        p.strokes(&shapes, w, color);
        let core = (size * 0.16).max(2.0);
        p.rounded(
            Rect::new(c - core * 0.5, c - core * 0.5, core, core),
            core * 0.5,
            color,
        );
    });
}

/// Luminous 3-stop horizontal gradient accent strip (iris -> sky -> sakura) with pill ends.
#[allow(dead_code)]
pub fn starlight_ribbon(ui: &mut Ui<'_>, height: f32) {
    let colors = skin::palette(ui.theme().is_dark());
    let c0 = colors.agent_accent;
    let c1 = colors.agent_scout;
    let c2 = colors.agent_builder;
    ui.canvas(Sizing::FILL, height).passive().paint(move |p| {
        let (w, h) = p.size();
        if w <= 1.0 {
            return;
        }
        let r = h * 0.5;
        let steps = 48usize;
        let sw = w / steps as f32;
        for i in 0..steps {
            let t = (i as f32 + 0.5) / steps as f32;
            let col = if t < 0.5 {
                c0.mix(c1, t * 2.0)
            } else {
                c1.mix(c2, (t - 0.5) * 2.0)
            };
            let x = i as f32 * sw;
            let seg_w = (sw + 0.75).min(w - x).max(0.0);
            if i == 0 || i + 1 == steps {
                p.rounded(Rect::new(x, 0.0, seg_w, h), r, col);
            } else {
                p.rect(Rect::new(x, 0.0, seg_w, h), col);
            }
        }
    });
}

/// Smooth rounded starlight progress bar.
pub fn progress_bar(ui: &mut Ui<'_>, fraction: f32, height: f32, c0: Color, c1: Color) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let track = colors.agent_border.alpha(if dark { 0.72 } else { 0.85 });
    let frac = fraction.clamp(0.0, 1.0);
    ui.canvas(Sizing::FILL, height).passive().paint(move |p| {
        let (w, h) = p.size();
        let r = h * 0.5;
        p.rounded(Rect::new(0.0, 0.0, w, h), r, track);
        let fill_w = (w * frac).max(if frac > 0.0 { h } else { 0.0 });
        if fill_w <= 0.5 {
            return;
        }
        let steps = ((fill_w / 6.0).ceil() as usize).clamp(4, 32);
        let sw = fill_w / steps as f32;
        for i in 0..steps {
            let t = (i as f32 + 0.5) / steps as f32;
            let col = c0.mix(c1, t);
            let x = i as f32 * sw;
            let seg_w = (sw + 0.8).min(fill_w - x).max(0.0);
            if i == 0 || i + 1 == steps {
                p.rounded(Rect::new(x, 0.0, seg_w, h), r, col);
            } else {
                p.rect(Rect::new(x, 0.0, seg_w, h), col);
            }
        }
    });
}

/// Luminous status dot with soft outer halo.
pub fn status_dot(ui: &mut Ui<'_>, color: Color, glow: bool) {
    ui.canvas(10.0, 10.0).passive().paint(move |p| {
        if glow {
            p.rounded(Rect::new(0.5, 0.5, 9.0, 9.0), 4.5, color.alpha(0.24));
        }
        p.rounded(Rect::new(2.5, 2.5, 5.0, 5.0), 2.5, color);
    });
}

/// Subtle inline role indicator: crisp dot + tinted text (no noisy pill border).
#[allow(dead_code)]
pub fn role_badge(ui: &mut Ui<'_>, role: AgentRole) {
    let colors = skin::palette(ui.theme().is_dark());
    let accent = role.accent(&colors);
    ui.row()
        .gap(5.0)
        .items_center()
        .children(|ui| {
            ui.canvas(5.5, 5.5).passive().paint(move |p| {
                p.rounded(Rect::new(0.0, 0.0, 5.5, 5.5), 2.75, accent);
            });
            ui.text(role.title())
                .text_size(12.0)
                .font_medium()
                .text_color(accent)
                .no_shrink();
        });
}

/// Soft category tag chip.
pub fn tactical_tag(ui: &mut Ui<'_>, label: &str, fg: Color, bg: Color) {
    ui.row()
        .px(7.0)
        .py(2.0)
        .rounded(6.0)
        .bg(bg)
        .items_center()
        .children(|ui| {
            ui.text(label)
                .text_size(11.0)
                .font_medium()
                .text_color(fg)
                .no_shrink();
        });
}

/// Calm status pill with running spinner or soft dot (no heavy border).
#[allow(dead_code)]
pub fn status_pill(ui: &mut Ui<'_>, status: &TaskStatus) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let (label, fg) = status_style(status, &colors);
    let running = matches!(
        status,
        TaskStatus::Running | TaskStatus::Verifying | TaskStatus::Cancelling
    );
    let glow = matches!(
        status,
        TaskStatus::Draft
            | TaskStatus::AwaitingApproval
            | TaskStatus::AwaitingAnswer
            | TaskStatus::WatchdogPaused
            | TaskStatus::AwaitingReview
            | TaskStatus::Succeeded
    );
    ui.row()
        .px(8.0)
        .py(2.5)
        .gap(5.0)
        .items_center()
        .rounded(999.0)
        .bg(fg.alpha(if dark { 0.14 } else { 0.09 }))
        .children(|ui| {
            if running {
                ui.spinner().size(11.0);
            } else {
                status_dot(ui, fg, glow);
            }
            ui.text(label)
                .text_size(11.5)
                .font_medium()
                .text_color(fg)
                .no_shrink();
        });
}

pub fn status_style(status: &TaskStatus, colors: &skin::Palette) -> (&'static str, Color) {
    match status {
        TaskStatus::Draft | TaskStatus::AwaitingApproval => ("待审批", colors.agent_accent),
        TaskStatus::Queued => ("排队中", colors.secondary),
        TaskStatus::Running => ("运行中", colors.agent_scout),
        TaskStatus::Verifying => ("校验中", colors.agent_scout),
        TaskStatus::Cancelling => ("取消中", colors.tertiary),
        TaskStatus::AwaitingAnswer => ("待回答", colors.orange_access),
        TaskStatus::WatchdogPaused => ("已暂停", colors.error),
        TaskStatus::AwaitingReview => ("待应用", colors.agent_builder),
        TaskStatus::Succeeded => ("已完成", colors.diff_add),
        TaskStatus::Failed => ("受阻", colors.error),
        TaskStatus::Cancelled => ("已取消", colors.tertiary),
        TaskStatus::Interrupted => ("已中断", colors.orange_access),
    }
}

pub fn attention_style(kind: AttentionKind, dark: bool, colors: &skin::Palette) -> (&'static str, Color) {
    match kind {
        AttentionKind::AwaitingAnswer => ("待回答", amber_accent(dark)),
        AttentionKind::WatchdogAlert => ("已暂停", colors.error),
        AttentionKind::AwaitingApproval => ("待审批", colors.agent_accent),
        AttentionKind::AwaitingReview => ("待应用补丁", colors.agent_builder),
        AttentionKind::Blocked => ("执行受阻", colors.error),
    }
}

pub fn attention_badge(ui: &mut Ui<'_>, count: usize) {
    if count == 0 {
        return;
    }
    let dark = ui.theme().is_dark();
    let fg = amber_accent(dark);
    ui.row()
        .px(6.0)
        .py(1.5)
        .rounded(999.0)
        .bg(fg.alpha(if dark { 0.22 } else { 0.14 }))
        .items_center()
        .children(|ui| {
            ui.text(count.to_string())
                .text_size(10.5)
                .font_semibold()
                .text_color(fg)
                .no_shrink();
        });
}

pub fn mandate_chip(ui: &mut Ui<'_>, mandate: &Mandate) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let label = match (mandate.access_mode.clone(), mandate.allow_shell) {
        (MandateAccess::ReadOnly, true) => format!("只读 + 命令查询 · 最多 {} 步", mandate.max_steps),
        (MandateAccess::ReadOnly, false) => format!("仅文件只读 · 最多 {} 步", mandate.max_steps),
        (MandateAccess::IsolatedEdit, true) => {
            format!("隔离副本修改 + 自测 · 最多 {} 步", mandate.max_steps)
        }
        (MandateAccess::IsolatedEdit, false) => {
            format!("仅隔离副本修改 · 最多 {} 步", mandate.max_steps)
        }
    };
    tactical_tag(ui, &label, colors.secondary, colors.agent_canvas);
}

pub fn notice_banner(ui: &mut Ui<'_>, text: &str) {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    ui.row()
        .w_fill()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .rounded(10.0)
        .bg(colors.diff_add.alpha(if dark { 0.16 } else { 0.10 }))
        .children(|ui| {
            status_dot(ui, colors.diff_add, true);
            ui.text(text)
                .text_size(12.5)
                .font_medium()
                .text_color(colors.diff_add)
                .w_fill();
        });
}

pub fn amber_accent(dark: bool) -> Color {
    if dark {
        Color::hex(0xf4be6a)
    } else {
        Color::hex(0xb86416)
    }
}

/// Primary starlight CTA button with WCAG-checked contrast in both Light and Dark modes.
pub fn primary_cta(ui: &mut Ui<'_>, label: &str, disabled: bool) -> bool {
    let dark = ui.theme().is_dark();
    let colors = skin::palette(dark);
    let bg = if disabled {
        colors.agent_tint
    } else {
        colors.agent_accent
    };
    let hover_bg = if disabled {
        bg
    } else if dark {
        colors.agent_accent.mix(Color::hex(0xffffff), 0.12)
    } else {
        colors.agent_accent.mix(Color::hex(0x1f2250), 0.12)
    };
    let fg = if disabled {
        colors.agent_accent.alpha(if dark { 0.62 } else { 0.58 })
    } else if dark {
        Color::hex(0x131626)
    } else {
        Color::hex(0xffffff)
    };
    let border = if disabled {
        colors.agent_accent.alpha(0.24)
    } else {
        bg
    };
    let (_, resp) = ui
        .row()
        .h(30.0)
        .px(13.0)
        .gap(6.0)
        .items_center()
        .rounded(999.0)
        .bg(bg)
        .border(1, border)
        .hover(|s| s.bg(hover_bg))
        .disabled(disabled)
        .children_with_response(|ui| {
            star_emblem(ui, 12.0, fg);
            ui.text(label)
                .text_size(12.5)
                .font_semibold()
                .text_color(fg)
                .no_shrink();
        });
    if !disabled && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    !disabled && resp.clicked()
}

pub fn workspace_name(cwd: &str) -> String {
    Path::new(cwd)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(cwd)
        .to_owned()
}
