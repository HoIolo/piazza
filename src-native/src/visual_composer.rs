use std::{
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use cpui::{Context, Key, Offscreen};

use crate::{
    mention_search::search_shallow_bfs,
    protocol::PiCommand,
    skin,
    visual::{Preview, write_preview},
    visual_fixture::fixture,
};

fn click(ctx: &mut Context, target: &mut Offscreen, app: &mut Preview, pos: (f32, f32)) {
    ctx.input.pointer = Some(pos);
    ctx.frame(target, app);
    (ctx.input.pressed, ctx.input.down) = (true, true);
    ctx.frame(target, app);
    (ctx.input.pressed, ctx.input.down, ctx.input.released) = (false, false, true);
    ctx.frame(target, app);
    ctx.input.released = false;
}

fn settle(ctx: &mut Context, target: &mut Offscreen, app: &mut Preview, frames: usize) {
    for _ in 0..frames {
        sleep(Duration::from_millis(16));
        ctx.frame(target, app);
    }
}

fn press_key(ctx: &mut Context, target: &mut Offscreen, app: &mut Preview, key: Key) {
    ctx.input.keys.push(key);
    ctx.frame(target, app);
    ctx.input.keys.clear();
}

fn make_sample_dir(prefix: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new().prefix(prefix).tempdir().unwrap();
    for i in 0..12 {
        std::fs::write(dir.path().join(format!("document_{i:02}.md")), "sample").unwrap();
    }
    dir
}

fn snap_to(dir: &Path, name: &str, target: &Offscreen) {
    let f = target.snapshot();
    write_preview(&dir.join(name), f.width, f.height, &f.pixels).unwrap();
}

fn cmd(name: &str, desc: &str) -> PiCommand {
    cmd_with_source(name, desc, "extension")
}

fn cmd_with_source(name: &str, desc: &str, source: &str) -> PiCommand {
    PiCommand {
        name: name.into(),
        description: desc.into(),
        source: source.into(),
    }
}

pub fn capture_composer_views(dir: &Path) {
    capture_dark_model_picker_500k(Some(dir));
    capture_dark_slash_menu(Some(dir));
    let tmp = make_sample_dir("piazza-mention-preview");
    let mut base = fixture(false);
    (base.project_trust, base.cwd) = ("always".into(), tmp.path().to_string_lossy().into_owned());
    base.chat.cwd = base.cwd.clone();
    base.chat.commands = vec![cmd("review", "审查当前工作区代码改动")];
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(true)));
    let mut target = Offscreen::new(1280.0, 800.0, 1.5).unwrap();
    settle(&mut ctx, &mut target, &mut app, 3);
    click(&mut ctx, &mut target, &mut app, (417.0, 748.0));
    settle(&mut ctx, &mut target, &mut app, 18);
    snap_to(dir, "dark-mention-panel.ppm", &target);
}

fn capture_dark_model_picker_500k(dir: Option<&Path>) {
    let mut base = fixture(false);
    base.project_trust = "always".into();
    if let Some(m) = &mut base.chat.model {
        m.context_window = 500_000;
    }
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(true)));
    let mut target = Offscreen::new(1280.0, 800.0, 1.5).unwrap();
    settle(&mut ctx, &mut target, &mut app, 3);
    click(&mut ctx, &mut target, &mut app, (1055.0, 748.0));
    settle(&mut ctx, &mut target, &mut app, 18);
    let f = target.snapshot();
    let lum = |x: usize, y: usize| ((f.pixels[y * f.width as usize + x] >> 16) & 0xff) as u8;
    let pill_ys: Vec<_> = (980..1080)
        .filter(|&y| (55..=90).contains(&lum(1470, y)))
        .collect();
    assert!(pill_ys.len() >= 25);
    let (y_top, y_bot) = (pill_ys[3], pill_ys[pill_ys.len() - 4]);
    let mid = lum(1470, y_top);
    for (cx, cy) in [(1425, y_top), (1515, y_top), (1425, y_bot), (1515, y_bot)] {
        assert!(lum(cx, cy).abs_diff(mid) <= 8);
    }
    if let Some(dir) = dir {
        snap_to(dir, "dark-model-picker-500k.ppm", &target);
    }
}

fn capture_dark_slash_menu(dir: Option<&Path>) {
    let mut base = fixture(false);
    (base.project_trust, base.chat.draft) = ("always".into(), "/".into());
    base.chat.commands = vec![
        cmd("subagents-watchdog", "Show or toggle subagent watchdog"),
        cmd("subagents-doctor", "Show subagent diagnostics"),
        cmd("subagents-inspect-rpc", "Internal host RPC bridge (hidden)"),
        cmd("review", "审查当前工作区代码改动"),
    ];
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(true)));
    let mut target = Offscreen::new(1280.0, 800.0, 1.5).unwrap();
    settle(&mut ctx, &mut target, &mut app, 18);
    let f = target.snapshot();
    let lum = |x: usize, y: usize| ((f.pixels[y * f.width as usize + x] >> 16) & 0xff) as u8;
    // Compact 560px slash popover spans ~x=590..1430 physical at 1.5x; probe Row 0 highlight at x=1050.
    let active_rows = (600..1020).filter(|&y| lum(1050, y) >= 44).count();
    assert!(
        active_rows >= 36,
        "SlashMenu Row 0 active bg missing: {active_rows}"
    );
    if let Some(dir) = dir {
        snap_to(dir, "dark-slash-menu.ppm", &target);
    }
    // Order: [0]=/new, [1]=/compact, [2]=/swarm, [3]=/subagents-watchdog, [4]=/subagents-doctor (-rpc filtered).
    for _ in 0..4 {
        press_key(&mut ctx, &mut target, &mut app, Key::Down);
    }
    assert_eq!(app.0.chat.slash_index, 4);
    press_key(&mut ctx, &mut target, &mut app, Key::Enter);
    assert_eq!(app.0.chat.draft, "/subagents-doctor ");
}

#[test]
fn semantic_badges_distinguish_command_types_and_filter_rpc_noise() {
    use std::collections::HashSet;
    use crate::{composer_menu, composer_slash_state::slash_items};

    let sample = [
        ("new", "builtin"),
        ("compact", "builtin"),
        ("swarm", "builtin"),
        ("skill:design", "skill"),
        ("weekly-note", "prompt"),
        ("run", "extension"),
        ("subagent-cost", "extension"),
        ("subagents-doctor", "extension"),
        ("subagents-watchdog", "extension"),
        ("subagents-guide", "extension"),
        ("subagents-refine", "extension"),
        ("subagents-fleet", "extension"),
        ("subagents", "extension"),
    ];
    let icons: HashSet<_> = sample
        .iter()
        .map(|(n, s)| composer_menu::command_icon(n, s))
        .collect();
    assert_eq!(
        icons.len(),
        sample.len(),
        "every representative command should map to a distinct semantic icon"
    );

    let mut base = fixture(false);
    base.chat.commands = vec![
        cmd("subagents-inspect-rpc", "Host integration bridge"),
        cmd_with_source("skill:ui-polish", "Polish UI micro-interactions", "skill"),
        cmd("run", "Run one subagent workflow"),
    ];
    let items = slash_items(&base.chat, "");
    assert!(!items.iter().any(|i| i.name.ends_with("-rpc")));
    assert_eq!(items[0].name, "new");
    assert_eq!(items[1].name, "compact");
    assert_eq!(items[2].name, "swarm");
    assert_eq!(items[3].name, "skill:ui-polish");
    assert_eq!(items[4].name, "run");
}

#[test]
#[ignore = "captures light & dark redesigned slash and mention popups into PIAZZA_MENU_PREVIEW"]
fn capture_redesigned_composer_popups() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("PIAZZA_MENU_PREVIEW").expect("set PIAZZA_MENU_PREVIEW"),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let tmp = make_sample_dir("piazza-menu-preview");
    std::fs::write(tmp.path().join("app.rs"), "fn main() {}").unwrap();
    std::fs::write(tmp.path().join("tokens.css"), ":root {}").unwrap();
    std::fs::write(tmp.path().join("hero.png"), "").unwrap();

    let commands = vec![
        cmd_with_source("skill:ui-polish", "Refine motion curves and surface spacing", "skill"),
        cmd_with_source("weekly-review", "Summarize commits and key milestones", "prompt"),
        cmd("subagents-watchdog", "Show or toggle the default-off subagent watchdog"),
        cmd("subagents", "Administer subagents: inspect metadata and update models, thinking, or prompts"),
        cmd("run", "Run one subagent through a workflow script: /run agent[output=file] [task]"),
        cmd("subagent-cost", "Show parent and subagent child usage cost for this session"),
        cmd("subagents-doctor", "Show subagent diagnostics"),
        cmd("subagents-inspect-rpc", "Host integration bridge (hidden)"),
        cmd("subagents-guide", "Show a packaged subagents guide topic"),
        cmd("subagents-refine", "Generate a bounded project-local refinement overlay for one subagent"),
        cmd("subagents-fleet", "Open the live subagent fleet inspector"),
    ];

    for (tag, dark) in [("light", false), ("dark", true)] {
        // 1. Slash menu
        let mut slash = fixture(dark);
        (slash.project_trust, slash.chat.draft) = ("always".into(), "/".into());
        slash.chat.commands = commands.clone();
        let (mut app, mut ctx) = (Preview(slash), Context::new(skin::theme(dark)));
        let mut target = Offscreen::new(1120.0, 740.0, 1.0).unwrap();
        settle(&mut ctx, &mut target, &mut app, 18);
        snap_to(&dir, &format!("slash-{tag}.ppm"), &target);

        // 2. Plus/Mention menu
        let mut mention = fixture(dark);
        mention.project_trust = "always".into();
        mention.cwd = tmp.path().to_string_lossy().into_owned();
        mention.chat.cwd = mention.cwd.clone();
        mention.chat.commands = commands.clone();
        mention.chat.attach_open = true;
        let (mut app2, mut ctx2) = (Preview(mention), Context::new(skin::theme(dark)));
        let mut target2 = Offscreen::new(1120.0, 740.0, 1.0).unwrap();
        settle(&mut ctx2, &mut target2, &mut app2, 18);
        snap_to(&dir, &format!("mention-{tag}.ppm"), &target2);
    }

    // 3. Topbar Open dropdown over scrolled timeline (top fade active)
    let target3 = render_topbar_open_over_scrolled_timeline();
    snap_to(&dir, "topbar-popover-fixed.ppm", &target3);

    // 4. Welcome screen after Tab focuses the rounded-pill red panda mascot
    let target4 = render_welcome_tab_focus();
    snap_to(&dir, "welcome-tab-focus-fixed.ppm", &target4);
}

fn render_topbar_open_over_scrolled_timeline() -> Offscreen {
    let mut base = fixture(true);
    base.external_apps = vec![
        crate::external::ExternalApp {
            name: "资源管理器".into(),
            path: "explorer".into(),
            icon: None,
        },
        crate::external::ExternalApp {
            name: "Windows Terminal".into(),
            path: "wt".into(),
            icon: None,
        },
    ];
    for i in 0..8 {
        base.chat.messages.push(crate::chat_ui::types::Message {
            role: if i % 2 == 0 { "user" } else { "assistant" }.into(),
            text: format!("第 {i} 轮详细回复内容，用来撑开足够长的历史滚动区域，确保顶部渐变淡出完全激活。").repeat(4),
            ..Default::default()
        });
    }
    let (mut app, mut ctx) = (
        Preview(base),
        Context::new(cpui::Theme {
            motion: 0.0,
            ..skin::theme(false)
        }),
    );
    let mut target = Offscreen::new(1120.0, 740.0, 1.0).unwrap();
    for _ in 0..4 {
        ctx.frame(&mut target, &mut app);
    }
    // Scroll upward slightly so the timeline is scrolled away from y=0 and top fade is at alpha=1.0.
    ctx.input.pointer = Some((680.0, 300.0));
    ctx.input.scroll = -240.0;
    ctx.frame(&mut target, &mut app);
    ctx.input.scroll = 0.0;
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    // Click the caret beside the folder icon in topbar::open (left of env & right window tools).
    let cw = crate::window_chrome::controls_width();
    let pr = crate::window_chrome::top_right_reserve()
        + crate::topbar::workspace_controls::extra_width(&app.0)
        + skin::layout().small;
    let caret_x = 1120.0 - skin::layout().small - pr - 28.0 - skin::layout().tiny - 9.0;
    let _ = cw;
    click(&mut ctx, &mut target, &mut app, (caret_x, 23.0));
    for _ in 0..3 {
        ctx.frame(&mut target, &mut app);
    }
    target
}

#[test]
fn topbar_open_dropdown_is_not_occluded_by_timeline_top_fade() {
    let target = render_topbar_open_over_scrolled_timeline();
    let snap = target.snapshot();
    let w = snap.width as usize;
    let luma = |x: usize, y: usize| -> u8 {
        let px = snap.pixels[y * w + x];
        let r = ((px >> 16) & 0xff) as u32;
        let g = ((px >> 8) & 0xff) as u32;
        let b = (px & 0xff) as u32;
        ((r * 299 + g * 587 + b * 114) / 1000) as u8
    };
    let pr = crate::window_chrome::top_right_reserve() + skin::layout().small;
    let menu_right = (1120.0 - skin::layout().small - pr - 28.0 - skin::layout().tiny) as usize;
    let menu_left = menu_right.saturating_sub(186);
    // Top row ("资源管理器") lies inside y=48..76 (right inside the 40px top fade band).
    // Before the fix, top fade washed dark ink (>0xB8); now crisp dark text ink (<0x68) must appear.
    let mut dark_ink_pixels = 0usize;
    for y in 48..76 {
        for x in menu_left..menu_right {
            if luma(x, y) < 0x68 {
                dark_ink_pixels += 1;
            }
        }
    }
    assert!(
        dark_ink_pixels >= 60,
        "top row of topbar dropdown appears washed out by top fade: only {dark_ink_pixels} crisp ink pixels"
    );
}

fn render_welcome_tab_focus() -> Offscreen {
    let base = fixture(false);
    // Keep motion > 0 so `welcome::mascot` takes its interactive `rounded(r-pill).as_button(...)` path.
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(false)));
    let mut target = Offscreen::new(1120.0, 740.0, 1.0).unwrap();
    let start = Instant::now();
    let mut step = |ms: u64, key: Option<Key>| {
        ctx.input.time = Some(start + Duration::from_millis(ms));
        if let Some(k) = key {
            ctx.input.keys.push(k);
        }
        ctx.frame(&mut target, &mut app);
        ctx.input.keys.clear();
    };
    step(0, None);
    step(20, None);
    // Tab 1 = sidebar resize handle; Tab 2 = welcome red panda mascot (`rounded(999)`).
    step(40, Some(Key::Tab));
    step(60, Some(Key::Tab));
    for i in 1..=12 {
        step(60 + i * 30, None);
    }
    target
}

#[test]
fn tab_focus_ring_on_pill_mascot_stays_tight_without_giant_blue_arcs() {
    let base = fixture(false);
    // Keep motion > 0 so `welcome::mascot` uses `.rounded(px("r-pill")).as_button(...)`!
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(false)));
    let mut target = Offscreen::new(1120.0, 740.0, 1.0).unwrap();
    let start = Instant::now();
    let mut t = 0u64;
    for _ in 0..3 {
        ctx.input.time = Some(start + Duration::from_millis(t));
        ctx.frame(&mut target, &mut app);
        t += 20;
    }
    let is_focus_blue = |px: u32| -> bool {
        let r = ((px >> 16) & 0xff) as i32;
        let g = ((px >> 8) & 0xff) as i32;
        let b = (px & 0xff) as i32;
        b - r > 12 && b > g
    };
    let mut saw_mascot_ring = false;
    for step_idx in 1..=8 {
        ctx.input.keys.push(Key::Tab);
        ctx.input.time = Some(start + Duration::from_millis(t));
        ctx.frame(&mut target, &mut app);
        ctx.input.keys.clear();
        t += 20;
        for _ in 0..10 {
            ctx.input.time = Some(start + Duration::from_millis(t));
            ctx.frame(&mut target, &mut app);
            t += 30;
        }
        let snap = target.snapshot();
        let w = snap.width as usize;
        // Stray giant arcs from unclamped rounded(999) used to sweep across the sidebar and far upper corners.
        let mut stray = 0usize;
        for y in 55..130 {
            for x in 310..460 {
                if is_focus_blue(snap.pixels[y * w + x]) {
                    stray += 1;
                }
            }
        }
        for y in 120..360 {
            for x in 20..220 {
                if is_focus_blue(snap.pixels[y * w + x]) {
                    stray += 1;
                }
            }
        }
        assert_eq!(
            stray, 0,
            "Tab step {step_idx}: found {stray} stray blue focus-ring arc pixels outside focused widget"
        );
        // Check that at least one Tab stop draws a clean tight blue focus ring around the mascot (~x=645..745, y=155..255).
        let mut mascot_ring_px = 0usize;
        for y in 150..260 {
            for x in 635..755 {
                if is_focus_blue(snap.pixels[y * w + x]) {
                    mascot_ring_px += 1;
                }
            }
        }
        if mascot_ring_px >= 120 {
            saw_mascot_ring = true;
        }
    }
    assert!(
        saw_mascot_ring,
        "expected Tab traversal to focus the welcome mascot and draw a tight circular focus ring"
    );
}

#[test]
fn dark_slash_and_context_pill_render_and_interact_cleanly() {
    capture_dark_slash_menu(None);
    capture_dark_model_picker_500k(None);
}

#[test]
fn plus_mention_panel_is_async_floating_full_height_and_keeps_composer_stationary() {
    let dir = make_sample_dir("piazza-mention-test");
    assert_eq!(search_shallow_bfs(dir.path().to_str().unwrap(), 8).len(), 8);
    let mut base = fixture(false);
    base.cwd = dir.path().to_string_lossy().into_owned();
    base.chat.cwd = base.cwd.clone();
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(true)));
    let mut target = Offscreen::new(1280.0, 800.0, 1.0).unwrap();
    settle(&mut ctx, &mut target, &mut app, 3);
    let before = target.snapshot().pixels.clone();
    let t0 = Instant::now();
    click(&mut ctx, &mut target, &mut app, (417.0, 748.0));
    assert!(app.0.chat.attach_open && t0.elapsed() < Duration::from_millis(80));
    settle(&mut ctx, &mut target, &mut app, 18);
    assert_eq!(app.0.chat.mention_search.hits().len(), 8);
    let after = target.snapshot();
    assert_ne!(&before[640450..640900], &after.pixels[640450..640900]);
    assert_eq!(&before[947650..948200], &after.pixels[947650..948200]);
    click(&mut ctx, &mut target, &mut app, (320.0, 200.0));
    ctx.frame(&mut target, &mut app);
    assert!(!app.0.chat.attach_open);
}

#[test]
fn digits_after_cjk_do_not_jitter_during_ime_preedit() {
    let sample = "1231321 达娃是比 17, 啊导哇打完的，12，达瓦";
    let mut base = fixture(false);
    base.chat.draft = sample.into();
    base.chat.focus_draft_end = true;
    let (mut app, mut ctx) = (Preview(base), Context::new(skin::theme(false)));
    let mut target = Offscreen::new(1280.0, 800.0, 1.0).unwrap();
    settle(&mut ctx, &mut target, &mut app, 4);
    let plain = target.snapshot().pixels.clone();

    ctx.input.preedit = "a".into();
    ctx.input.preedit_cursor = Some((1, 1));
    ctx.frame(&mut target, &mut app);
    let composing = target.snapshot().pixels.clone();

    // Text line starts around y=672..702, x=410..700 covers "1231321 达娃是比 17, 啊导哇打完的，12"
    // well left of the trailing "达瓦a" preedit. Digits must stay pixel-identical during preedit.
    let w = 1280usize;
    let mut diff_px = 0usize;
    for y in 668..706 {
        for x in 408..690 {
            if plain[y * w + x] != composing[y * w + x] {
                diff_px += 1;
            }
        }
    }
    assert_eq!(
        diff_px, 0,
        "digits/text before IME preedit shifted or resized ({diff_px} changed pixels)"
    );
}

#[test]
fn session_mention_wraps_highlighted_pill_and_renders_structured_bubble_card() {
    use crate::{
        chat_ui::{
            attachments::{AttachmentKind, format_prompt_attachments, split_prompt_attachments},
            types::Message,
        },
        composer_mention_list::{MentionItems, MentionSelection},
        composer_session_refs::{SessionRef, compose_prompt},
        sessions::{ProjectGroup, SessionMeta},
    };

    let mut base = fixture(false);
    let cwd = r"C:\Users\admin\Desktop".to_owned();
    let cur_path = r"C:\Users\admin\.pi\agent\sessions\cur.jsonl".to_owned();
    let ref_path = r"C:\Users\admin\.pi\agent\sessions\h3.jsonl".to_owned();
    let other_path = r"C:\Users\admin\.pi\agent\sessions\other.jsonl".to_owned();
    base.cwd = cwd.clone();
    base.chat.cwd = cwd.clone();
    base.chat.session_file = Some(cur_path.clone());
    base.chat.connected = true;
    base.projects.groups = vec![
        ProjectGroup {
            cwd: r"C:\Users\admin\other".into(),
            name: "other".into(),
            latest_ms: 500,
            sessions: vec![SessionMeta {
                id: "o1".into(),
                path: other_path.clone(),
                title: "其他项目会话".into(),
                timestamp: "2026-12-29".into(),
                modified_ms: 500,
                created_ms: 500,
            }],
        },
        ProjectGroup {
            cwd: cwd.clone(),
            name: "Desktop".into(),
            latest_ms: 900,
            sessions: vec![
                SessionMeta {
                    id: "cur".into(),
                    path: cur_path.clone(),
                    title: "当前会话不应出现".into(),
                    timestamp: "2026-12-30".into(),
                    modified_ms: 950,
                    created_ms: 950,
                },
                SessionMeta {
                    id: "h3".into(),
                    path: ref_path.clone(),
                    title: "夸克网盘分享的 H3 加速效果检查".into(),
                    timestamp: "2026-12-30".into(),
                    modified_ms: 900,
                    created_ms: 900,
                },
            ],
        },
    ];

    // Empty query surfaces recent sessions (current project first, excluding active session).
    let empty_items = MentionItems::collect(&base.chat, &base.projects.groups, "", false, true);
    assert_eq!(empty_items.sessions.len(), 2);
    assert_eq!(empty_items.sessions[0].reference.path, ref_path);
    assert_eq!(empty_items.sessions[1].reference.path, other_path);

    // Inline @H3 matches the H3 session and Enter attaches a highlighted wrapped pill while stripping @H3.
    base.chat.draft = "请结合 @H3".into();
    let filtered = MentionItems::collect(&base.chat, &base.projects.groups, "H3", false, true);
    assert_eq!(
        filtered.selectable_items(),
        vec![MentionSelection::Session(SessionRef {
            title: "夸克网盘分享的 H3 加速效果检查".into(),
            project: "Desktop".into(),
            path: ref_path.clone(),
        })]
    );

    let (mut app, mut ctx) = (
        Preview(base),
        Context::new(cpui::Theme {
            motion: 0.0,
            ..skin::theme(false)
        }),
    );
    let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
    ctx.frame(&mut target, &mut app);
    ctx.input.keys.push(cpui::Key::Enter);
    ctx.frame(&mut target, &mut app);
    ctx.frame(&mut target, &mut app);

    assert_eq!(app.0.chat.draft, "请结合 ");
    assert_eq!(app.0.chat.session_refs.len(), 1);
    assert_eq!(app.0.chat.session_refs[0].path, ref_path);

    // Highlighted pill renders inside composer with accessible remove button.
    let remove_bounds = ctx
        .accessibility()
        .nodes
        .iter()
        .find_map(|(_, n)| {
            (n.label() == Some("移除引用会话：夸克网盘分享的 H3 加速效果检查"))
                .then(|| n.bounds())
                .flatten()
        })
        .expect("highlighted session reference pill remove button must render in composer");

    // Composed wire prompt round-trips losslessly and renders cleanly as a bubble card.
    let wired = compose_prompt("帮我补装缺的节点", &app.0.chat.session_refs);
    let (body, attachments) = split_prompt_attachments(&wired);
    assert_eq!(body, "帮我补装缺的节点");
    assert_eq!(attachments.len(), 1);
    assert_eq!(
        attachments[0].kind,
        AttachmentKind::Session {
            path: ref_path.clone(),
            project: "Desktop".into(),
        }
    );
    assert_eq!(format_prompt_attachments(&body, &attachments), wired);

    app.0.chat.messages.push(Message {
        role: "user".into(),
        text: wired,
        ..Message::default()
    });
    ctx.frame(&mut target, &mut app);
    let has_bubble_card = ctx
        .accessibility()
        .nodes
        .iter()
        .any(|(_, n)| n.value() == Some("引用会话 · Desktop"));
    assert!(
        has_bubble_card,
        "sent user message should render structured 引用会话 card instead of raw JSON"
    );

    // Clicking the pill's remove button clears the session reference cleanly.
    click(
        &mut ctx,
        &mut target,
        &mut app,
        (
            ((remove_bounds.x0 + remove_bounds.x1) * 0.5) as f32,
            ((remove_bounds.y0 + remove_bounds.y1) * 0.5) as f32,
        ),
    );
    assert!(app.0.chat.session_refs.is_empty());
}
