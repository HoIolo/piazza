use std::time::{Duration, Instant};

use cpui::{Context, Offscreen};

use super::{Clip, Frames, LABEL, Player, timing};
use crate::{skin, visual::Preview, visual_fixture::fixture, welcome::tests::save};

#[test]
fn all_poses_fit_and_return_to_the_same_perch() {
    let mut cache = Frames::default();
    let still = cache.get(Clip::Perch, 0, 48).unwrap();
    for clip in [
        Clip::Blink,
        Clip::Type,
        Clip::Watch,
        Clip::Love,
        Clip::Sleep,
        Clip::Joy,
    ] {
        for i in 0..clip.count() {
            let frame = cache.get(clip, i, 48).unwrap();
            assert_eq!(frame.size(), (96, 48));
            if i == 0 || i == clip.count() - 1 {
                assert!(still.rgba() == frame.rgba(), "{clip:?} {i}");
            }
        }
    }
}

#[test]
fn typing_has_a_cooldown_and_clicks_take_priority() {
    let ms = Duration::from_millis;
    let mut p = Player::new(ms(0), false, 0);
    p.update(ms(1), false, 1, true);
    p.update(ms(100), false, 3, true);
    assert_eq!(p.sample(ms(121)).0, Clip::Type);
    assert_eq!(p.sample(ms(121)).1, 3);
    assert_eq!(p.sample(ms(650)).0, Clip::Perch);
    p.update(ms(700), false, 4, true);
    assert_eq!(p.sample(ms(700)).0, Clip::Perch);
    p.update(ms(710), true, 0, true);
    assert_eq!(p.sample(ms(710)).0, Clip::Watch);
    p.update(ms(950), false, 0, true);
    assert_eq!(p.sample(ms(950)).0, Clip::Joy);
    assert!(p.interact(ms(970), true, true));
    p.update(ms(980), true, 0, true);
    assert_eq!(p.sample(ms(1100)).0, Clip::Love);
    assert_eq!(p.sample(ms(2400)), (Clip::Perch, 0, timing().1));
    p.update(ms(2410), false, 0, false);
    assert_eq!(p.sample(ms(2410)).0, Clip::Perch);
}

fn position(ctx: &Context) -> Option<(f32, f32)> {
    let tree = ctx.accessibility();
    let (_, node) = tree.nodes.iter().find(|(_, n)| n.label() == Some(LABEL))?;
    let b = node.bounds()?;
    Some((((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32))
}

#[test]
fn pet_appears_only_in_an_unobstructed_conversation() {
    let mut theme = skin::theme(false);
    theme.motion = 0.18;
    let mut ctx = Context::new(theme);
    let mut target = Offscreen::new(1000.0, 640.0, 1.0).unwrap();
    let mut app = Preview(fixture(false));
    let mut now = Instant::now();
    let mut visible = |app: &mut Preview| {
        for _ in 0..8 {
            now += Duration::from_millis(50);
            ctx.input.time = Some(now);
            ctx.frame(&mut target, app);
        }
        position(&ctx).is_some()
    };
    assert!(!visible(&mut app));
    app.0.chat.generating = true;
    assert!(visible(&mut app));
    app.0.chat.ui.follow_up_queue.push("继续".into());
    assert!(!visible(&mut app));
    app.0.chat.ui.follow_up_queue.clear();
    assert!(visible(&mut app));
}

#[test]
fn idle_nap_has_a_single_wakeup_and_can_be_interrupted() {
    let (step, rest) = timing();
    let mut t = Duration::ZERO;
    let mut player = Player::new(t, false, 0);
    for _ in 0..5 {
        t += rest;
        assert_eq!(player.sample(t).0, Clip::Blink);
        t += step * Clip::Blink.count() as u32;
        assert_eq!(player.sample(t).0, Clip::Perch);
    }
    t += rest;
    assert_eq!(player.sample(t).0, Clip::Sleep);
    t += step * (Clip::Sleep.count() as u32 / 2);
    assert_eq!(player.sample(t).2, rest);
    assert!(player.interact(t, true, true));
    assert_eq!(player.sample(t).0, Clip::Love);
}

#[test]
#[ignore = "captures the native chat in PIAZZA_NATIVE_PREVIEW"]
fn capture_perch() {
    let out = std::path::PathBuf::from(std::env::var_os("PIAZZA_NATIVE_PREVIEW").unwrap());
    for (name, dark, scale) in [("light", false, 1.0), ("dark", true, 1.25)] {
        let mut app = Preview(fixture(true));
        let mut theme = skin::theme(dark);
        theme.motion = 0.18;
        let mut ctx = Context::new(theme);
        let mut target = Offscreen::new(1200.0, 820.0, scale).unwrap();
        let start = Instant::now();
        for i in 0..89 {
            ctx.input.time = Some(start + Duration::from_millis(i * 40));
            if i == 11 {
                ctx.input.pointer = position(&ctx);
            }
            ctx.input.down = i == 18 || i == 80;
            ctx.input.pressed = ctx.input.down;
            ctx.input.released = i == 19 || i == 81;
            if i == 51 {
                ctx.input.pointer = None;
                ctx.input.text.push_str(&"栗栗陪我写代码\n".repeat(5));
            }
            if i == 65 {
                app.0.chat.attach_open = true;
            }
            if i == 75 {
                app.0.chat.attach_open = false;
                ctx.input.pointer = Some((994.0, 774.0));
            }
            ctx.frame(&mut target, &mut app);
            let label = match i {
                10 => "chat",
                28 => "love",
                61 => "typing",
                74 => "menu",
                88 => "picker",
                _ => continue,
            };
            save(&target, out.join(format!("{name}-{label}.png")));
            match i {
                10 => assert!(position(&ctx).unwrap().1 > 655.0),
                28 => assert!(app.0.chat.draft.is_empty()),
                61 => {
                    assert_eq!(app.0.chat.draft, "栗栗陪我写代码\n".repeat(5));
                    assert!(position(&ctx).unwrap().1 < 640.0);
                }
                74 => assert!(position(&ctx).is_none()),
                _ => (),
            }
        }
    }
}
