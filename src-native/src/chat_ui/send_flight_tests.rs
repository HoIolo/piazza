use std::time::{Duration, Instant};

use cpui::{Context, Offscreen, Rect};

use super::{
    live_steer::PendingSteer,
    send_flight::{ComposerOrigin, FlightKind, compute_pose, flight_duration, status_reveal_at},
    types::Message,
    visual_chat::rich_app,
};
use crate::{skin, visual::Preview};

#[test]
fn compute_pose_arcs_smoothly_from_composer_to_right_bubble() {
    let origin = ComposerOrigin {
        textarea: Rect::new(340.0, 680.0, 700.0, 44.0),
        card: Rect::new(324.0, 666.0, 732.0, 102.0),
    };
    let target = Rect::new(820.0, 520.0, 236.0, 42.0);

    let p0 = compute_pose(origin, target, target, true, 0.0, 0.0, false);
    assert!((p0.x - 324.0).abs() < 0.01, "start x={}", p0.x);
    assert!((p0.y - 670.0).abs() < 0.01, "start y={}", p0.y);
    assert!(p0.bg_alpha <= 0.001);
    assert!(p0.shadow_alpha <= 0.001);
    assert!(p0.clip_h.is_none());

    let p_early = compute_pose(origin, target, target, true, 0.0, 0.12, false);
    let p_mid = compute_pose(origin, target, target, true, 0.0, 0.45, false);
    let p_end = compute_pose(origin, target, target, true, 0.0, 1.0, false);

    // Monotonic rightward and upward progression.
    assert!(p0.x < p_early.x && p_early.x < p_mid.x && p_mid.x < p_end.x);
    assert!(p0.y > p_early.y && p_early.y > p_mid.y && p_mid.y > p_end.y);

    // Vertical ascent leads horizontal sweep for a natural convex upward-then-rightward arc.
    let frac_x = (p_early.x - p0.x) / (p_end.x - p0.x);
    let frac_y = (p0.y - p_early.y) / (p0.y - p_end.y);
    assert!(
        frac_y > frac_x + 0.05,
        "expected vertical launch to lead horizontal sweep: frac_y={frac_y}, frac_x={frac_x}"
    );

    // Bubble capsule blooms early and lifts with a soft mid-air shadow that settles to 0 on landing.
    assert!(p_early.bg_alpha > 0.5 && p_mid.bg_alpha >= 0.99);
    assert!(p_mid.shadow_alpha > 0.01);
    assert!((p_end.x - target.x).abs() < 0.01);
    assert!((p_end.y - target.y).abs() < 0.01);
    assert!(p_end.shadow_alpha <= 0.001);
}

#[test]
fn compute_pose_projects_target_through_remaining_scroll() {
    let origin = ComposerOrigin {
        textarea: Rect::new(340.0, 680.0, 700.0, 44.0),
        card: Rect::new(324.0, 666.0, 732.0, 102.0),
    };
    // Simulate scroll offset still 600px above the new bottom: raw target.y is off-screen at 1120,
    // while projected resting y is 520.
    let target = Rect::new(820.0, 1120.0, 236.0, 42.0);
    let p_early = compute_pose(origin, target, target, true, 600.0, 0.15, false);
    assert!(
        p_early.y < origin.textarea.y,
        "bubble must never dip downward off-screen: y={}",
        p_early.y
    );
    let p_end = compute_pose(origin, target, target, true, 600.0, 1.0, false);
    assert!((p_end.y - 520.0).abs() < 0.01);
}

#[test]
fn tall_prompt_unrolls_height_smoothly_during_flight() {
    let origin = ComposerOrigin {
        textarea: Rect::new(340.0, 600.0, 700.0, 120.0),
        card: Rect::new(324.0, 586.0, 732.0, 178.0),
    };
    let target = Rect::new(560.0, 310.0, 496.0, 340.0);
    let p0 = compute_pose(origin, target, target, true, 0.0, 0.0, false);
    let p_mid = compute_pose(origin, target, target, true, 0.0, 0.25, false);
    let p_end = compute_pose(origin, target, target, true, 0.0, 1.0, false);
    let h0 = p0.clip_h.expect("tall prompt clips at launch");
    let h_mid = p_mid.clip_h.expect("tall prompt unrolls mid-flight");
    assert!(h0 >= 139.0 && h0 < h_mid && h_mid < target.h);
    assert!(p_end.clip_h.is_none());
}

#[test]
fn status_reveal_waits_for_launch_then_fades_in() {
    assert_eq!(status_reveal_at(0.0), 0.0);
    assert_eq!(status_reveal_at(0.30), 0.0);
    let mid = status_reveal_at(0.60);
    assert!(mid > 0.3 && mid < 1.0, "mid reveal={mid}");
    assert!((status_reveal_at(1.0) - 1.0).abs() < 0.001);
}

#[test]
fn offscreen_composer_send_flies_smoothly_and_respects_reduced_motion() {
    let dur_ms = (flight_duration(0.18) * 1000.0).round() as u64;
    assert_eq!(dur_ms, 280);

    // 1. Normal motion: smooth multi-frame flight from bottom-left composer to right bubble.
    let mut pv = Preview(rich_app());
    let mut theme = skin::theme(false);
    theme.motion = 0.18;
    let mut ctx = Context::new(theme);
    let mut target = Offscreen::new(1240.0, 780.0, 1.0).unwrap();
    let t0 = Instant::now();
    let step = |ctx: &mut Context, target: &mut Offscreen, pv: &mut Preview, ms: u64| {
        ctx.input.time = Some(t0 + Duration::from_millis(ms));
        ctx.frame(target, pv)
    };
    step(&mut ctx, &mut target, &mut pv, 0);
    step(&mut ctx, &mut target, &mut pv, 16);

    // Simulate user sending a prompt from the composer.
    pv.0.chat.ui.send_flight.arm_from_recorded();
    let text = "帮我把这个发送动效做得特别丝滑".to_owned();
    pv.0.chat.prompt = Some(text.clone());
    pv.0.chat.ui.start_turn();
    pv.0.chat
        .ui
        .send_flight
        .launch_if_armed(FlightKind::Prompt, text, Vec::new());
    pv.0.chat.ui.history.begin_send_scroll();

    let out0 = step(&mut ctx, &mut target, &mut pv, 32);
    assert!(out0.repaint);
    assert!(pv.0.chat.ui.send_flight.is_active());
    assert!(pv.0.chat.ui.send_flight.composer_hides_placeholder());
    let pose0 = pv.0.chat.ui.send_flight.last_pose().expect("launch pose");

    step(&mut ctx, &mut target, &mut pv, 64);
    let pose1 = pv.0.chat.ui.send_flight.last_pose().expect("early pose");

    step(&mut ctx, &mut target, &mut pv, 148);
    let pose2 = pv.0.chat.ui.send_flight.last_pose().expect("mid pose");
    assert!(!pv.0.chat.ui.send_flight.composer_hides_placeholder());

    assert!(
        pose0.x < pose1.x && pose1.x < pose2.x,
        "expected rightward glide: {:.1} -> {:.1} -> {:.1}",
        pose0.x,
        pose1.x,
        pose2.x
    );
    assert!(
        pose0.y > pose1.y && pose1.y > pose2.y,
        "expected upward glide: {:.1} -> {:.1} -> {:.1}",
        pose0.y,
        pose1.y,
        pose2.y
    );

    // After dur-slow (280ms), flight completes cleanly and hands off to the real user bubble.
    step(&mut ctx, &mut target, &mut pv, 32 + dur_ms + 16);
    assert!(!pv.0.chat.ui.send_flight.is_active());
    assert!(pv.0.chat.ui.send_flight.last_pose().is_none());

    // 2. Reduced motion (theme.motion == 0.0): completes instantaneously with zero delay.
    let mut pv_rm = Preview(rich_app());
    let mut rm_theme = skin::theme(false);
    rm_theme.motion = 0.0;
    let mut ctx_rm = Context::new(rm_theme);
    step(&mut ctx_rm, &mut target, &mut pv_rm, 0);
    pv_rm.0.chat.ui.send_flight.arm_from_recorded();
    let rm_text = "无动效模式直接落位".to_owned();
    pv_rm.0.chat.prompt = Some(rm_text.clone());
    pv_rm.0.chat.ui.start_turn();
    pv_rm
        .0
        .chat
        .ui
        .send_flight
        .launch_if_armed(FlightKind::Prompt, rm_text, Vec::new());
    step(&mut ctx_rm, &mut target, &mut pv_rm, 16);
    assert!(!pv_rm.0.chat.ui.send_flight.is_active());
}

#[test]
fn offscreen_mid_turn_steer_flies_to_trailing_bubble() {
    let mut pv = Preview(rich_app());
    let mut theme = skin::theme(true);
    theme.motion = 0.18;
    let mut ctx = Context::new(theme);
    let mut target = Offscreen::new(1240.0, 780.0, 1.0).unwrap();
    let t0 = Instant::now();
    let step = |ctx: &mut Context, target: &mut Offscreen, pv: &mut Preview, ms: u64| {
        ctx.input.time = Some(t0 + Duration::from_millis(ms));
        ctx.frame(target, pv)
    };
    step(&mut ctx, &mut target, &mut pv, 0);
    step(&mut ctx, &mut target, &mut pv, 16);

    let steer_text = "顺便把深色模式阴影也调柔和一点".to_owned();
    pv.0.chat.ui.send_flight.arm_from_recorded();
    pv.0.chat.ui.pending_steers.push(PendingSteer {
        id: "steer:1".into(),
        message: Message {
            role: "user".into(),
            text: steer_text.clone(),
            steered: true,
            timestamp: Some(9_999_999),
            ..Default::default()
        },
    });
    pv.0.chat
        .ui
        .send_flight
        .launch_if_armed(FlightKind::Steer, steer_text, Vec::new());
    pv.0.chat.ui.history.begin_send_scroll();

    step(&mut ctx, &mut target, &mut pv, 32);
    let p0 = pv.0.chat.ui.send_flight.last_pose().expect("steer start");
    step(&mut ctx, &mut target, &mut pv, 110);
    let p1 = pv.0.chat.ui.send_flight.last_pose().expect("steer mid");
    assert!(p1.x > p0.x && p1.y < p0.y, "{p0:?} -> {p1:?}");
    step(&mut ctx, &mut target, &mut pv, 340);
    assert!(!pv.0.chat.ui.send_flight.is_active());
}

#[test]
#[ignore = "captures send-flight animation frames into PIAZZA_FLIGHT_PREVIEW"]
fn capture_send_flight_frames() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("PIAZZA_FLIGHT_PREVIEW").expect("set PIAZZA_FLIGHT_PREVIEW"),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let mut pv = Preview(rich_app());
    let mut theme = skin::theme(false);
    theme.motion = 0.18;
    let mut ctx = Context::new(theme);
    let mut target = Offscreen::new(1180.0, 760.0, 1.0).unwrap();
    let t0 = Instant::now();
    let step = |ctx: &mut Context, target: &mut Offscreen, pv: &mut Preview, ms: u64| {
        ctx.input.time = Some(t0 + Duration::from_millis(ms));
        ctx.frame(target, pv)
    };
    let text = "用户从输入框发送消息到右侧气泡，整个过程很丝滑".to_owned();
    pv.0.chat.draft = text.clone();
    for ms in (0..=260).step_by(20) {
        step(&mut ctx, &mut target, &mut pv, ms);
    }
    let f = target.snapshot();
    crate::visual::write_preview(&dir.join("00-before.ppm"), f.width, f.height, &f.pixels).unwrap();

    pv.0.chat.ui.send_flight.arm_from_recorded();
    pv.0.chat.draft.clear();
    pv.0.chat.prompt = Some(text.clone());
    pv.0.chat.ui.start_turn();
    pv.0.chat
        .ui
        .send_flight
        .launch_if_armed(FlightKind::Prompt, text, Vec::new());
    pv.0.chat.ui.history.begin_send_scroll();

    for (tag, ms) in [
        ("01-launch-0ms", 280),
        ("02-arc-48ms", 328),
        ("03-mid-120ms", 400),
        ("04-land-320ms", 600),
    ] {
        step(&mut ctx, &mut target, &mut pv, ms);
        let f = target.snapshot();
        crate::visual::write_preview(&dir.join(format!("{tag}.ppm")), f.width, f.height, &f.pixels)
            .unwrap();
    }
}
