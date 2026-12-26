use std::{f32::consts::PI, time::Duration};

use cpui::{Color, Place, Rect, Ui};

use super::{
    attachments::{PromptAttachment, render_files_mode, split_prompt_attachments},
    message_images,
    types::{Message, MessageImage},
};
use crate::{skin, skin_motion};

const BUBBLE_PX: f32 = 16.0;
const BUBBLE_PY: f32 = 10.0;
const PLACEHOLDER_HIDE_END: f32 = 0.22;
const BG_BLOOM_END: f32 = 0.36;
const STATUS_REVEAL_START: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightKind {
    Prompt,
    Steer,
}

#[derive(Clone, Copy, Debug)]
pub struct ComposerOrigin {
    pub textarea: Rect,
    pub card: Rect,
}

impl ComposerOrigin {
    fn valid(self) -> bool {
        self.textarea.w > 0.0 && self.textarea.h > 0.0 && self.card.w > 0.0 && self.card.h > 0.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FlightPose {
    pub x: f32,
    pub y: f32,
    pub clip_h: Option<f32>,
    pub bg_alpha: f32,
    pub media_alpha: f32,
    pub shadow_alpha: f32,
}

struct ActiveFlight {
    id: u64,
    kind: FlightKind,
    raw_text: String,
    text: String,
    attachments: Vec<PromptAttachment>,
    images: Vec<MessageImage>,
    origin: ComposerOrigin,
    started_at: Option<Duration>,
    progress: f32,
    target_content: Rect,
    target_bubble: Rect,
    inner_width: f32,
    matched_this_pass: bool,
    seen_match: bool,
}

#[derive(Default)]
pub struct SendFlight {
    seq: u64,
    recorded_origin: Option<ComposerOrigin>,
    armed_origin: Option<ComposerOrigin>,
    active: Option<ActiveFlight>,
    last_pose: Option<FlightPose>,
}

impl SendFlight {
    pub fn record_textarea(&mut self, textarea: Rect) {
        if textarea.w <= 0.0 || textarea.h <= 0.0 {
            return;
        }
        let card = self
            .recorded_origin
            .map(|o| o.card)
            .filter(|r| r.w > 0.0 && r.h > 0.0)
            .unwrap_or_else(|| {
                Rect::new(
                    (textarea.x - BUBBLE_PX).max(0.0),
                    (textarea.y - 14.0).max(0.0),
                    textarea.w + BUBBLE_PX * 2.0,
                    textarea.h + 56.0,
                )
            });
        self.recorded_origin = Some(ComposerOrigin { textarea, card });
    }

    pub fn record_origin(&mut self, textarea: Rect, card: Rect) {
        let origin = ComposerOrigin { textarea, card };
        if origin.valid() {
            self.recorded_origin = Some(origin);
        }
    }

    pub fn arm_from_composer(&mut self, textarea: Rect, card: Rect) {
        self.record_origin(textarea, card);
        self.armed_origin = self.recorded_origin;
    }

    pub fn arm_from_recorded(&mut self) {
        self.armed_origin = self.recorded_origin;
    }

    pub fn disarm(&mut self) {
        self.armed_origin = None;
    }

    pub fn clear(&mut self) {
        self.armed_origin = None;
        self.active = None;
        self.last_pose = None;
    }

    pub fn launch_if_armed(&mut self, kind: FlightKind, raw_text: String, images: Vec<MessageImage>) {
        let Some(origin) = self.armed_origin.take().filter(|o| o.valid()) else {
            return;
        };
        let (text, attachments) = split_prompt_attachments(&raw_text);
        if text.is_empty() && attachments.is_empty() && images.is_empty() {
            return;
        }
        self.seq = self.seq.wrapping_add(1);
        self.active = Some(ActiveFlight {
            id: self.seq,
            kind,
            raw_text,
            text,
            attachments,
            images,
            origin,
            started_at: None,
            progress: 0.0,
            target_content: Rect::new(0.0, 0.0, 0.0, 0.0),
            target_bubble: Rect::new(0.0, 0.0, 0.0, 0.0),
            inner_width: 0.0,
            matched_this_pass: false,
            seen_match: false,
        });
        self.last_pose = None;
    }

    /// Advances flight progress before rendering exchanges so the landing frame hands off
    /// cleanly to the real user bubble with zero blank frames and zero double-vision.
    pub fn begin_render(&mut self, ui: &mut Ui<'_>) {
        let Some(flight) = self.active.as_mut() else {
            self.last_pose = None;
            return;
        };
        let duration = flight_duration(ui.theme().motion);
        if duration <= 0.0 {
            self.active = None;
            self.last_pose = None;
            return;
        }
        let now = ui.elapsed();
        let started = *flight.started_at.get_or_insert(now);
        let elapsed = now.saturating_sub(started).as_secs_f32();
        let u = (elapsed / duration).clamp(0.0, 1.0);
        if u >= 1.0 {
            self.active = None;
            self.last_pose = None;
            return;
        }
        flight.progress = u;
        flight.matched_this_pass = false;
        ui.request_repaint();
    }

    #[cfg(test)]
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn composer_hides_placeholder(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|f| f.progress < PLACEHOLDER_HIDE_END)
    }

    pub fn status_reveal(&self, is_last: bool) -> f32 {
        let Some(flight) = self.active.as_ref() else {
            return 1.0;
        };
        if !is_last || flight.kind != FlightKind::Prompt {
            return 1.0;
        }
        status_reveal_at(flight.progress)
    }

    pub fn matches_prompt(&self, is_last: bool, msg: &Message) -> bool {
        self.active.as_ref().is_some_and(|f| {
            is_last && f.kind == FlightKind::Prompt && f.raw_text == msg.text
        })
    }

    pub fn matches_steer(&self, is_last_exchange: bool, is_last_steer: bool, msg: &Message) -> bool {
        self.active.as_ref().is_some_and(|f| {
            is_last_exchange
                && is_last_steer
                && f.kind == FlightKind::Steer
                && f.raw_text == msg.text
        })
    }

    pub fn record_target(&mut self, content_rect: Rect, bubble_rect: Rect, inner_width: f32) {
        let Some(flight) = self.active.as_mut() else {
            return;
        };
        flight.matched_this_pass = true;
        flight.seen_match = true;
        flight.inner_width = inner_width;
        if content_rect.w > 0.0 && content_rect.h > 0.0 {
            flight.target_content = content_rect;
        }
        if bubble_rect.w > 0.0 && bubble_rect.h > 0.0 {
            flight.target_bubble = bubble_rect;
        }
    }

    #[cfg(test)]
    pub(crate) fn last_pose(&self) -> Option<FlightPose> {
        self.last_pose
    }

    /// Renders the passive airborne bubble overlay on top of the chat timeline and bottom fade.
    pub fn render_overlay(&mut self, ui: &mut Ui<'_>, remaining_scroll: f32) {
        let Some(flight) = self.active.as_ref() else {
            self.last_pose = None;
            return;
        };
        if !flight.matched_this_pass {
            if flight.seen_match || flight.progress > 0.15 {
                self.active = None;
                self.last_pose = None;
            }
            return;
        }
        let dark = ui.theme().is_dark();
        let layout = skin::layout();
        let colors = skin::palette(dark);
        let pose = compute_pose(
            flight.origin,
            flight.target_content,
            flight.target_bubble,
            !flight.text.is_empty(),
            remaining_scroll,
            flight.progress,
            dark,
        );
        self.last_pose = Some(pose);

        let content_max = if flight.inner_width > 0.0 {
            (flight.inner_width * 0.70).max(120.0)
        } else {
            (flight.origin.card.w * 0.70).max(120.0)
        };
        let resting_bubble = colors.canvas.mix(colors.bubble.alpha(1.0), colors.bubble.a);
        let bubble_bg = resting_bubble.alpha(pose.bg_alpha);
        let shadow = (pose.shadow_alpha > 0.002)
            .then(|| Color::hex(0x000000).alpha(pose.shadow_alpha));
        let fixed_w = (flight.target_content.w > 0.0).then_some(flight.target_content.w);
        let (text, attachments, images) = (&flight.text, &flight.attachments, &flight.images);

        ui.key(("send-flight-overlay", flight.id), |ui| {
            let mut overlay = ui
                .passive_overlay(Place::Exact(pose.x, pose.y))
                .items_end()
                .gap(layout.small);
            if let Some(w) = fixed_w {
                overlay = overlay.w(w);
            } else {
                overlay = overlay.max_w(content_max);
            }
            if let Some(h) = pose.clip_h {
                overlay = overlay.h(h).overflow_hidden();
            }
            overlay.children(|ui| {
                if !images.is_empty() {
                    ui.column()
                        .items_end()
                        .opacity(pose.media_alpha)
                        .children(|ui| message_images::render_passive(ui, images));
                }
                if !attachments.is_empty() {
                    ui.column()
                        .items_end()
                        .opacity(pose.media_alpha)
                        .children(|ui| render_files_mode(ui, attachments, false));
                }
                if !text.is_empty() {
                    let mut bubble = ui
                        .column()
                        .max_w(content_max)
                        .px(BUBBLE_PX)
                        .py(BUBBLE_PY)
                        .rounded(layout.bubble)
                        .bg(bubble_bg);
                    if let Some(shadow_color) = shadow {
                        bubble = bubble.shadow(14.0, 5.0, shadow_color);
                    }
                    bubble.children(|ui| {
                        let body = ui.theme().font_size;
                        let (ink, _, _) = crate::markdown_blocks::reading_ink(dark);
                        ui.text(text)
                            .text_size(body)
                            .line_height(1.55)
                            .text_color(ink);
                    });
                }
            });
        });
    }
}

pub fn flight_duration(theme_motion: f32) -> f32 {
    if theme_motion <= 0.0 {
        0.0
    } else {
        theme_motion * skin_motion::motion_factor("dur-slow")
    }
}

pub fn status_reveal_at(u: f32) -> f32 {
    let t = ((u - STATUS_REVEAL_START) / (1.0 - STATUS_REVEAL_START)).clamp(0.0, 1.0);
    skin_motion::ease_out(t)
}

/// Computes the exact subpixel pose of the flying bubble for normalized linear progress `u ∈ [0, 1]`.
///
/// Vertical ascent follows the canonical `--ease` curve while horizontal sweep lags subtly
/// (`ty^1.28`), tracing a smooth convex upward-then-rightward arc directly onto the projected
/// resting coordinates `(target.x, target.y - remaining_scroll)`.
pub fn compute_pose(
    origin: ComposerOrigin,
    target_content: Rect,
    target_bubble: Rect,
    has_text: bool,
    remaining_scroll: f32,
    u: f32,
    dark: bool,
) -> FlightPose {
    let u = u.clamp(0.0, 1.0);
    let ty = skin_motion::ease(u);
    let tx = ty.powf(1.28);
    let bg_alpha = skin_motion::ease((u / BG_BLOOM_END).clamp(0.0, 1.0));
    let media_alpha = skin_motion::ease((u / 0.45).clamp(0.0, 1.0));
    let lift = (PI * u).sin().max(0.0).powf(0.85);
    let peak_shadow = if dark { 0.22 } else { 0.075 };
    let shadow_alpha = lift * bg_alpha * peak_shadow;

    let default_x = (origin.textarea.x - BUBBLE_PX).max(origin.card.x);
    let default_y = origin.textarea.y - BUBBLE_PY;

    if target_content.w <= 0.0 || target_content.h <= 0.0 {
        return FlightPose {
            x: default_x,
            y: default_y,
            clip_h: None,
            bg_alpha,
            media_alpha,
            shadow_alpha,
        };
    }

    let (start_x, start_y) = if has_text && target_bubble.w > 0.0 && target_bubble.h > 0.0 {
        let dx = (target_bubble.x - target_content.x).max(0.0);
        let dy = (target_bubble.y - target_content.y).max(0.0);
        let max_x = (origin.card.right() - target_content.w).max(origin.card.x);
        (
            (origin.textarea.x - BUBBLE_PX - dx).clamp(origin.card.x, max_x),
            origin.textarea.y - BUBBLE_PY - dy,
        )
    } else {
        let max_x = (origin.card.right() - target_content.w).max(origin.card.x);
        (
            (origin.card.x + BUBBLE_PX).clamp(origin.card.x, max_x),
            origin.card.y + 12.0,
        )
    };

    let dest_x = target_content.x;
    let dest_y = target_content.y - remaining_scroll.max(0.0);
    let x = start_x + (dest_x - start_x) * tx;
    let y = start_y + (dest_y - start_y) * ty;

    let clip_h = if target_content.h > origin.card.h + 4.0 {
        let start_h = (origin.textarea.h + BUBBLE_PY * 2.0)
            .max(42.0)
            .min(target_content.h);
        let h = start_h + (target_content.h - start_h) * ty;
        (h < target_content.h - 0.5).then_some(h)
    } else {
        None
    };

    FlightPose {
        x,
        y,
        clip_h,
        bg_alpha,
        media_alpha,
        shadow_alpha,
    }
}
