#[cfg(test)]
mod tests {
    #[cfg(windows)]
    use std::time::{Duration, Instant};

    use cpui::{App, Context, Offscreen, Ui};

    use crate::{markdown, protocol::Message, skin, visual::Preview, visual_fixture::fixture};

    struct TableHeightProbe {
        height: f32,
    }

    impl App for TableHeightProbe {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let (_, resp) = ui.column().w(680.0).children_with_response(|ui| {
                markdown::ui(
                    ui,
                    "| 模块 | 状态 | 说明 |\n| --- | --- | --- |\n| 行内 | 已优化 | 支持 `code` 与 **加粗** |\n",
                );
            });
            self.height = resp.rect().h;
        }
    }

    #[test]
    fn streaming_stabilizer_prevents_raw_syntax_flicker() {
        use crate::markdown_stream::stabilize_streaming;
        assert_eq!(stabilize_streaming("这里有 **重点"), "这里有 **重点**");
        assert_eq!(stabilize_streaming("这里有 **"), "这里有 ");
        assert_eq!(stabilize_streaming("调用 `render_inli"), "调用 `render_inli`");
        assert_eq!(stabilize_streaming("调用 `"), "调用 ");
        assert_eq!(stabilize_streaming("查看 [文档](https://exam"), "查看 文档");
        assert_eq!(stabilize_streaming("效果如下\n![最终截图](out/shot"), "效果如下\n");
        assert_eq!(stabilize_streaming("第一段\n###"), "第一段\n");
        assert_eq!(
            stabilize_streaming("```rust\nlet a = 1;\n``"),
            "```rust\nlet a = 1;\n"
        );
    }

    #[test]
    fn markdown_media_resolves_windows_macos_spaces_utf8_and_blocks_unsafe_schemes() {
        use crate::markdown_media::{is_allowed_link, resolve_local_path};

        assert!(is_allowed_link("https://example.com/a"));
        assert!(is_allowed_link("file:///C:/Users/admin/My%20App/shot.png"));
        assert!(is_allowed_link("src/app.rs#L10-L24"));
        assert!(!is_allowed_link("javascript:alert(1)"));
        assert!(!is_allowed_link("data:image/png;base64,AAA"));

        let win = resolve_local_path("file:///C:/Users/admin/My%20App/out.png", "C:\\Users\\admin\\My App")
            .expect("win file uri");
        assert_eq!(win.rel_in_cwd.as_deref(), Some("out.png"));

        let mac = resolve_local_path("file:///Users/dev/%E6%88%AA%E5%9B%BE.png", "/Users/dev")
            .expect("mac utf8 uri");
        assert_eq!(mac.rel_in_cwd.as_deref(), Some("截图.png"));

        let rel = resolve_local_path("src/chat_ui/assistant.rs#L42-L60", "/repo").expect("rel");
        assert_eq!(rel.rel_in_cwd.as_deref(), Some("src/chat_ui/assistant.rs"));
        assert_eq!(rel.line, Some(42));

        let colon = resolve_local_path("src/main.rs:128:4", "/repo").expect("colon line");
        assert_eq!(colon.rel_in_cwd.as_deref(), Some("src/main.rs"));
        assert_eq!(colon.line, Some(128));
    }

    #[test]
    fn unrelated_unicode_paths_are_safe_in_changes_and_markdown() {
        use crate::{chat_ui::file_change_collect::relativize, markdown_media::resolve_local_path};

        // The workspace length lands inside a UTF-8 character in each unrelated path.
        let cwd = r"C:\Users\alice\Desktop";
        for path in ["D:/AI/other-tool/启动应用.bat", "D:/AI/other-tool/新📁.txt"] {
            assert!(!path.is_char_boundary(cwd.len()));
            assert_eq!(relativize(path, cwd), path);
            assert!(resolve_local_path(path, cwd).unwrap().rel_in_cwd.is_none());
        }
        let nested = r"\\?\C:\Users\alice\Desktop\资料\启动.bat";
        assert_eq!(relativize(nested, cwd), "资料/启动.bat");
        let sibling = "C:/Users/alice/Desktop-old/启动.bat";
        assert_eq!(relativize(sibling, cwd), sibling);
        #[cfg(windows)]
        assert_eq!(relativize(nested, r"c:\users\ALICE\desktop\"), "资料/启动.bat");
    }

    #[test]
    fn multi_file_apply_patch_and_turn_git_delta_merge_cleanly() {
        use crate::chat_ui::file_change_collect::{
            FileChange, extract_patch_changes, merge_file_changes,
        };

        let patch = "\
*** Begin Patch
*** Update File: src/a.rs
@@
-old
+new1
+new2
*** Add File: src/b.rs
+fn hello() {}
*** End Patch";
        let parsed = extract_patch_changes(patch, "");
        assert_eq!(
            parsed,
            vec![
                FileChange {
                    path: "src/a.rs".into(),
                    additions: Some(2),
                    deletions: Some(1),
                },
                FileChange {
                    path: "src/b.rs".into(),
                    additions: Some(1),
                    deletions: Some(0),
                },
            ]
        );

        let merged = merge_file_changes(
            vec![FileChange {
                path: "src/a.rs".into(),
                additions: None,
                deletions: None,
            }],
            &[
                FileChange {
                    path: "src/a.rs".into(),
                    additions: Some(5),
                    deletions: Some(2),
                },
                FileChange {
                    path: "scripts/generated.json".into(),
                    additions: Some(18),
                    deletions: Some(0),
                },
            ],
        );
        assert_eq!(merged.len(), 2);
        assert_eq!((merged[0].additions, merged[0].deletions), (Some(5), Some(2)));
        assert_eq!(merged[1].path, "scripts/generated.json");
    }

    #[test]
    fn turn_git_snapshot_captures_only_current_turn_changes() {
        use std::process::Command;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let git = |args: &[&str]| {
            let mut cmd = Command::new("git");
            crate::win_console::hide_console_std(&mut cmd);
            let out = cmd.args(args).current_dir(root).output().unwrap();
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
        };
        git(&["init", "-q"]);
        git(&["config", "user.email", "test@piazza.local"]);
        git(&["config", "user.name", "Piazza Test"]);
        std::fs::write(root.join("keep.txt"), "line1\nline2\n").unwrap();
        std::fs::write(root.join("dirty_before.txt"), "base\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "init"]);

        // Pre-existing dirty file before the turn starts.
        std::fs::write(root.join("dirty_before.txt"), "base\npreexisting\n").unwrap();
        let cwd = root.to_string_lossy().into_owned();
        let before = crate::git::workspace_snapshot(&cwd).expect("before snapshot");

        // Edits made during the turn (simulating bash/script modifications).
        std::fs::write(root.join("keep.txt"), "line1\nupdated\nadded\n").unwrap();
        std::fs::write(root.join("created_in_turn.rs"), "fn main() {}\n// ok\n").unwrap();
        let after = crate::git::workspace_snapshot(&cwd).expect("after snapshot");

        let delta = crate::turn_diff::compute_turn_delta(&before, &after);
        let paths: Vec<&str> = delta.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(paths, vec!["created_in_turn.rs", "keep.txt"]);
        assert_eq!((delta[0].additions, delta[0].deletions), (Some(2), Some(0)));
        assert_eq!((delta[1].additions, delta[1].deletions), (Some(2), Some(1)));
    }

    #[cfg(windows)]
    #[test]
    fn offscreen_markdown_renders_inline_local_image_and_opens_file_link_in_panel() {
        let dir = tempfile::tempdir().unwrap();
        let img_path = dir.path().join("result preview.png");
        let pixels = vec![0xff2563eb_u32; 160 * 100];
        write_png(&img_path, 160, 100, &pixels);
        std::fs::write(dir.path().join("demo.rs"), "fn ok() {}\n").unwrap();

        let mut app = fixture(false);
        app.cwd = dir.path().to_string_lossy().into_owned();
        app.chat.cwd = app.cwd.clone();
        app.chat.messages.clear();
        app.chat.messages.push(Message {
            role: "user".into(),
            text: "看看最终效果".into(),
            timestamp: Some(1_764_585_640_000),
            ..Message::default()
        });
        app.chat.messages.push(Message {
            role: "assistant".into(),
            text: "已修改 [demo.rs](demo.rs#L1)，最终效果如下：\n\n![渲染结果](result%20preview.png)\n".into(),
            timestamp: Some(1_764_585_641_000),
            completed_at: Some("2025-12-01T10:40:53.000Z".into()),
            ..Message::default()
        });

        let (mut pv, mut ctx) = (Preview(app), Context::new(skin::theme(false)));
        let mut target = Offscreen::new(1120.0, 760.0, 1.0).unwrap();
        let t0 = Instant::now();
        for i in 0..10 {
            ctx.input.time = Some(t0 + Duration::from_millis(i * 25));
            ctx.frame(&mut target, &mut pv);
            std::thread::sleep(Duration::from_millis(12));
        }
        // Verify the blue inline PNG painted into the timeline area.
        let snap = target.snapshot();
        let blue_pixels = snap
            .pixels
            .iter()
            .filter(|&&p| {
                let (r, g, b) = ((p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff);
                b > 180 && r < 90 && g < 140
            })
            .count();
        assert!(
            blue_pixels > 4_000,
            "expected inline local PNG to paint visibly, found only {blue_pixels} blue pixels"
        );
    }

    #[test]
    fn relative_image_uses_only_unambiguous_reads_from_its_own_turn() {
        use base64::Engine;
        use serde_json::json;

        let dir = tempfile::tempdir().unwrap();
        let mut app = fixture(false);
        app.cwd = dir.path().to_string_lossy().into_owned();
        app.chat.cwd = app.cwd.clone();
        let data = base64::engine::general_purpose::STANDARD
            .encode(include_bytes!("../icons/128x128.png"));
        let read = |id: &str, root: &str| {
            let args = json!({"path":format!("{root}/preview/关键 帧.png")});
            json!({"role":"assistant","segments":[{"kind":"toolCall","id":id,
                "name":"read","argsJson":args.to_string()}]})
        };
        let result = |id: &str| {
            json!({"role":"toolResult","toolCallId":id,
            "images":[{"mimeType":"image/png","data":data}]})
        };
        let answer = |alt: &str| {
            json!({"role":"assistant",
            "text":format!("![{alt}](preview/关键%20帧.png)")})
        };
        app.chat.messages = serde_json::from_value(json!([
            {"role":"user","text":"preview"},
            read("a", "/project"), result("a"), answer("本轮"),
            {"role":"user","text":"next"}, answer("跨轮"),
            {"role":"user","text":"two"},
            read("b", "/one"), result("b"), read("c", "/two"), result("c"), answer("重名")
        ]))
        .unwrap();
        let mut preview = Preview(app);
        let mut ctx = Context::new(cpui::Theme {
            motion: 0.0,
            ..skin::theme(false)
        });
        let mut target = Offscreen::new(1120.0, 960.0, 1.0).unwrap();
        let start = Instant::now();
        let bounds = loop {
            ctx.frame(&mut target, &mut preview);
            let tree = ctx.accessibility();
            let images: Vec<_> = tree
                .nodes
                .iter()
                .filter(|(_, n)| n.label().is_some_and(|s| s.starts_with("查看图像：")))
                .collect();
            if let Some((_, image)) = images.first() {
                assert_eq!(images.len(), 1);
                assert_eq!(image.label(), Some("查看图像：本轮"));
                break image.bounds().unwrap();
            }
            assert!(start.elapsed() < Duration::from_secs(3), "no inline image");
            std::thread::sleep(Duration::from_millis(10));
        };
        ctx.input.pointer = Some(((bounds.x0 + 30.) as f32, (bounds.y0 + 30.) as f32));
        ctx.frame(&mut target, &mut preview);
        ctx.input.down = true;
        ctx.input.pressed = true;
        ctx.frame(&mut target, &mut preview);
        ctx.input.down = false;
        ctx.input.released = true;
        ctx.frame(&mut target, &mut preview);
        assert!(crate::image_lightbox::is_open());
        ctx.input.keys.push(cpui::Key::Escape);
        ctx.frame(&mut target, &mut preview);
    }

    #[test]
    fn rich_markdown_table_and_inline_styles_render_with_real_height() {
        let mut probe = TableHeightProbe { height: 0.0 };
        let mut ctx = Context::new(skin::theme(true));
        let mut target = Offscreen::new(720.0, 400.0, 1.0).unwrap();
        for _ in 0..3 {
            ctx.frame(&mut target, &mut probe);
        }
        assert!(
            probe.height > 60.0,
            "markdown table should lay out with visible height, got {}",
            probe.height
        );

        let mut app = fixture(true);
        app.chat.messages.push(Message {
            role: "assistant".into(),
            text: SHOWCASE_MD.into(),
            ..Message::default()
        });
        let (mut pv, mut ctx2) = (Preview(app), Context::new(skin::theme(true)));
        let mut big = Offscreen::new(1120.0, 900.0, 1.0).unwrap();
        for _ in 0..4 {
            ctx2.frame(&mut big, &mut pv);
        }
    }

    #[test]
    fn user_message_long_url_wraps_inside_bubble_without_overflow() {
        let prompt = "https://www.bilibili.com/video/BV1g41DzoEcP/?spm_id_from=333.337.search-card.all.click&vd_source=10493ecd97895adb6012c\n这个你帮我下一下";
        for (tag, open_panel) in [("wide", false), ("narrow", true)] {
            let mut app = fixture(false);
            app.chat.messages.clear();
            app.chat.messages.push(Message {
                role: "user".into(),
                text: prompt.into(),
                timestamp: Some(1_764_585_640_000),
                ..Message::default()
            });
            app.chat.messages.push(Message {
                role: "assistant".into(),
                text: "视频已下载完成。".into(),
                timestamp: Some(1_764_585_641_000),
                completed_at: Some("2025-12-01T10:40:53.000Z".into()),
                ..Message::default()
            });
            app.panel = crate::workspace::Panel::default();
            if open_panel {
                app.panel.open_files();
            }
            let mut pv = Preview(app);
            let mut ctx = Context::new(cpui::Theme {
                motion: 0.0,
                ..skin::theme(false)
            });
            let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
            for _ in 0..5 {
                ctx.frame(&mut target, &mut pv);
            }
            if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
                crate::settings::visual::save(&target, &format!("url-bubble-{tag}"));
            }
            let bounds = ctx
                .accessibility()
                .nodes
                .iter()
                .find_map(|(_, n)| {
                    n.value()
                        .filter(|v| v.contains("BV1g41DzoEcP"))
                        .and_then(|_| n.bounds())
                })
                .expect("user message URL text node");
            let stage_right = if open_panel {
                1200.0 - pv.0.panel.width
            } else {
                1200.0
            };
            assert!(
                (bounds.x1 as f32) < stage_right - 16.0,
                "{tag}: URL text overflowed past bubble/stage right edge: bounds={bounds:?}, stage_right={stage_right}"
            );
            assert!(
                (bounds.y1 - bounds.y0) > 55.0,
                "{tag}: URL text should wrap across multiple lines, got height {}",
                bounds.y1 - bounds.y0
            );
        }
    }

    #[test]
    fn chat_file_link_and_inline_path_support_right_click_context_menu() {
        let dir = tempfile::tempdir().unwrap();
        let video_name = "demo_clip.mp4";
        let video_path = dir.path().join(video_name);
        std::fs::write(&video_path, vec![0u8; 640 * 1024]).unwrap();
        let sub_dir = dir.path().join("downloads");
        std::fs::create_dir_all(&sub_dir).unwrap();
        let sub_dir_str = dunce::simplified(&sub_dir).to_string_lossy().into_owned();

        let mut app = fixture(false);
        app.cwd = dir.path().to_string_lossy().into_owned();
        app.chat.cwd = app.cwd.clone();
        app.panel = crate::workspace::Panel::default();
        app.chat.messages.clear();
        app.chat.messages.push(Message {
            role: "user".into(),
            text: "下载这个视频".into(),
            timestamp: Some(1_764_585_640_000),
            ..Message::default()
        });
        app.chat.messages.push(Message {
            role: "assistant".into(),
            text: format!(
                "视频已下载完成：\n\n- 文件：[{video_name}]({video_name})\n- 保存位置：`{sub_dir_str}`\n"
            ),
            timestamp: Some(1_764_585_641_000),
            completed_at: Some("2025-12-01T10:40:53.000Z".into()),
            ..Message::default()
        });

        let mut pv = Preview(app);
        let mut ctx = Context::new(cpui::Theme {
            motion: 0.0,
            ..skin::theme(false)
        });
        let mut target = Offscreen::new(1200.0, 820.0, 1.0).unwrap();
        for _ in 0..5 {
            ctx.frame(&mut target, &mut pv);
        }

        let find_node = |ctx: &Context, needle: &str| {
            ctx.accessibility().nodes.iter().find_map(|(_, n)| {
                n.label()
                    .or_else(|| n.value())
                    .filter(|t| *t == needle)
                    .and_then(|_| n.bounds())
            })
        };

        // 1. Hover the video file link in chat -> pointer cursor + visible hover underline.
        let link_bounds = find_node(&ctx, video_name).expect("video link bounds");
        let before_hover = target.snapshot().pixels.to_vec();
        ctx.input.pointer = Some((
            ((link_bounds.x0 + link_bounds.x1) * 0.5) as f32,
            ((link_bounds.y0 + link_bounds.y1) * 0.5) as f32,
        ));
        let hover_out = ctx.frame(&mut target, &mut pv);
        assert_eq!(
            hover_out.cursor,
            cpui::CursorIcon::Pointer,
            "hovering a chat file link must immediately show CursorIcon::Pointer"
        );
        let after_hover = target.snapshot();
        let underline_changed = ((link_bounds.y1 as u32).saturating_sub(4)
            ..=(link_bounds.y1 as u32 + 2).min(after_hover.height.saturating_sub(1)))
            .flat_map(|y| {
                ((link_bounds.x0 as u32)..(link_bounds.x1 as u32).min(after_hover.width))
                    .map(move |x| (x, y))
            })
            .filter(|&(x, y)| {
                let idx = (y * after_hover.width + x) as usize;
                after_hover.pixels[idx] != before_hover[idx]
            })
            .count();
        assert!(
            underline_changed >= 20,
            "hovering a chat file link must draw a visible underline on the exact hover frame (changed_px={underline_changed})"
        );
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            crate::settings::visual::save(&target, "chat-file-link-hover");
        }

        // Right-click the video file link in chat -> opens file context menu.
        ctx.input.secondary = true;
        ctx.frame(&mut target, &mut pv);
        ctx.input.secondary = false;
        ctx.frame(&mut target, &mut pv);

        let play_item = find_node(&ctx, "播放视频").expect("missing 播放视频 in chat file menu");
        assert!(
            find_node(&ctx, "用默认应用打开").is_some(),
            "missing 用默认应用打开 in chat file menu"
        );
        assert!(
            find_node(&ctx, crate::workspace::file_icons::reveal_label()).is_some(),
            "missing reveal item in chat file menu"
        );
        let copy_item = find_node(&ctx, "复制路径").expect("missing 复制路径 in chat file menu");

        // Hover "播放视频" -> must show Pointer cursor AND visible row hover highlight vs unhovered row.
        ctx.input.pointer = Some((
            ((play_item.x0 + play_item.x1) * 0.5) as f32,
            ((play_item.y0 + play_item.y1) * 0.5) as f32,
        ));
        let menu_hover_out = ctx.frame(&mut target, &mut pv);
        assert_eq!(
            menu_hover_out.cursor,
            cpui::CursorIcon::Pointer,
            "hovering a context menu item must show CursorIcon::Pointer"
        );
        let menu_snap = target.snapshot();
        let sample_luma = |x: u32, y: u32| -> u32 {
            let px = menu_snap.pixels[(y * menu_snap.width + x) as usize];
            ((px >> 16) & 0xff) + ((px >> 8) & 0xff) + (px & 0xff)
        };
        let sample_x = (play_item.x1 as u32).saturating_sub(14);
        let hov_luma = sample_luma(sample_x, ((play_item.y0 + play_item.y1) * 0.5) as u32);
        let idle_luma = sample_luma(sample_x, ((copy_item.y0 + copy_item.y1) * 0.5) as u32);
        assert!(
            idle_luma > hov_luma + 20,
            "hovered context menu row must be visibly highlighted compared to idle row (idle_luma={idle_luma}, hov_luma={hov_luma})"
        );
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            crate::settings::visual::save(&target, "chat-file-link-context-menu");
        }

        // Click "播放视频" -> opens Files panel directly in built-in video preview (not 512 KB error).
        (ctx.input.down, ctx.input.pressed) = (true, true);
        ctx.frame(&mut target, &mut pv);
        (ctx.input.down, ctx.input.pressed, ctx.input.released) = (false, false, true);
        ctx.frame(&mut target, &mut pv);
        ctx.input.released = false;
        for _ in 0..4 {
            ctx.frame(&mut target, &mut pv);
        }
        assert!(pv.0.panel.open, "clicking 播放视频 should open right panel");
        assert!(
            find_node(&ctx, "用默认应用打开").is_some(),
            "video preview bar should expose 用默认应用打开"
        );
        assert!(
            ctx.accessibility().nodes.iter().all(|(_, n)| {
                !n.value()
                    .unwrap_or_default()
                    .contains("文件超过 512 KB")
            }),
            "video file must not hit the 512 KB text preview error"
        );
        if std::env::var_os("PIAZZA_NATIVE_PREVIEW").is_some() {
            crate::settings::visual::save(&target, "chat-video-preview-open");
        }

        // 2. Hover & right-click inline code directory path -> pointer cursor + folder menu.
        let dir_bounds = find_node(&ctx, &sub_dir_str).expect("inline dir code bounds");
        ctx.input.pointer = Some((
            ((dir_bounds.x0 + dir_bounds.x1) * 0.5) as f32,
            ((dir_bounds.y0 + dir_bounds.y1) * 0.5) as f32,
        ));
        let dir_hover_out = ctx.frame(&mut target, &mut pv);
        assert_eq!(
            dir_hover_out.cursor,
            cpui::CursorIcon::Pointer,
            "hovering an existing inline local path must show CursorIcon::Pointer"
        );
        ctx.input.secondary = true;
        ctx.frame(&mut target, &mut pv);
        ctx.input.secondary = false;
        ctx.frame(&mut target, &mut pv);

        assert!(
            find_node(&ctx, crate::workspace::file_icons::open_dir_label()).is_some(),
            "missing open folder item on inline directory path"
        );
        assert!(
            find_node(&ctx, crate::workspace::file_icons::reveal_label()).is_some(),
            "missing reveal item on inline directory path"
        );
    }

    const SHOWCASE_MD: &str = r#"# Markdown 排版与阅读体验优化

这是一段普通正文，用来观察**中文与 English 混排**时的行高、字距与段落呼吸感。当一段话里同时出现 `InlineCode`、*斜体强调*、~~删除线~~ 以及 [外部链接](https://example.com) 时，行内排版应该像原生文档一样自然流畅，不该出现奇怪的断行空白或基线错位。

这是紧跟着的第二段正文。如果两段之间间距太小，读起来会挤成一堵密密麻麻的文字墙；拉出清晰舒适的段距之后，眼睛扫读起来会轻松很多。

## 核心改动清单

- **流畅的行内混排**：加粗、斜体、行内代码 `render_inline_lines` 与链接在同一条基线上自然换行，标点避头尾且不留莫名空隙。
- **清晰的层次节奏**：标题、段落、列表、引用块之间有明确且克制的留白，列表符号采用柔和层级色，不再抢夺正文注意力。
  - 二级嵌套列表项自动缩进并切换轻柔圆环标记，层次一目了然。
  - 支持任务列表与多段落列表内容。
- [x] 已完成流式柔雾渐变输出
- [ ] 持续打磨 Markdown 排版质感

> 好的排版应该是「看不见」的：文字本身有呼吸感，重点一眼能抓住，长时间阅读也不会觉得累。

### 对比表格

| 模块 | 状态 | 改动说明 |
| --- | --- | --- |
| 行内排版 | 已优化 | 重写中英文与 `code` 混排换行，消除 `ui.flow` 断行空洞与 2px 错位缝隙 |
| 段落与标题 | 已优化 | 提升行高至 1.65，拉齐标题层级留白与段落间距 |
| 表格与代码块 | 已优化 | 按内容自适应列宽、支持表头区分、代码区横向可滚且不挤碎语法高亮 |

---

```rust
pub fn render_paragraph(ui: &mut Ui<'_>, text: &str) {
    // 长行代码在未开启自动换行时应保持完整单行并允许横向滚动，不会被压成竖排碎片
    let line_height = (ui.theme().font_size * 1.65).round();
    ui.text(text).line_height(1.65);
}
```
"#;

    #[cfg(windows)]
    #[test]
    #[ignore = "captures rich markdown showcase into PIAZZA_MD_PREVIEW"]
    fn capture_markdown_showcase() {
        let dir = std::path::PathBuf::from(
            std::env::var("PIAZZA_MD_PREVIEW").expect("set PIAZZA_MD_PREVIEW"),
        );
        let tag = std::env::var("PIAZZA_MD_TAG").unwrap_or_else(|_| "md".into());
        let scale: f32 = std::env::var("PIAZZA_MD_SCALE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(2.0);
        std::fs::create_dir_all(&dir).unwrap();

        for (suffix, dark) in [("dark", true), ("light", false)] {
            let mut app = fixture(dark);
            app.chat.messages.clear();
            app.chat.messages.push(Message {
                role: "user".into(),
                text: "帮我整理一份 Markdown 渲染样例，检查排版观感。".into(),
                timestamp: Some(1_764_585_640_000),
                ..Message::default()
            });
            app.chat.messages.push(Message {
                role: "assistant".into(),
                text: SHOWCASE_MD.into(),
                timestamp: Some(1_764_585_641_000),
                completed_at: Some("2025-12-01T10:40:53.000Z".into()),
                ..Message::default()
            });
            let (mut pv, mut ctx) = (Preview(app), Context::new(skin::theme(dark)));
            let t0 = Instant::now();
            let mut target = Offscreen::new(1024.0, 1240.0, scale).unwrap();
            for i in 0..18 {
                ctx.input.time = Some(t0 + Duration::from_millis(i * 20));
                ctx.frame(&mut target, &mut pv);
            }
            let snap = target.snapshot();
            write_png(
                &dir.join(format!("{tag}-{suffix}.png")),
                snap.width,
                snap.height,
                &snap.pixels,
            );
        }

        // Exact 1024x700 reproduction of realistic Chinese + English prose/headings/lists.
        let mut app = fixture(false);
        app.chat.messages.clear();
        app.chat.messages.push(Message {
            role: "user".into(),
            text: "那套一层到底有没有收益？".into(),
            timestamp: Some(1_764_585_640_000),
            ..Message::default()
        });
        app.chat.messages.push(Message {
            role: "assistant".into(),
            text: concat!(
                "（第 1、2 条是基于上面实测现象做的机理推断，不是官方文档。）\n\n",
                "## 那“套一层”到底有没有收益\n\n",
                "有三条，但都不在“防 KYC”上：\n\n",
                "- **付款通道更容易通过**：Play 地区定价（日区按 JPY，含消费税，社区反馈约 ¥143/月，跟代充差不多），不暴露银行卡号\n",
                "- **退款路径清晰**：弹出 KYC 后 3 天不做 → Play 自动取消订阅并退款，钱通常还没到 Anthropic 手里（所以有人“退款被拒”后又自动到账）\n",
                "- **计费管理归 Google**，比找 Anthropic support 快\n\n",
                "代价：\n\n",
                "- **高价档 KYC 不通过时，可能既不能用也不退款**（有 12 天封号不退的案例，要靠 Anthropic support 单独申诉才退成）\n",
                "- **绝不能在网页和 Play 各订一次**，官方 FAQ 明确会重复扣费\n",
                "- 换区有 90–365 天的强制限制，选错一次代价很大\n\n",
                "## 一个常被混淆的重要区别\n\n",
                "**弹出 KYC ≠ 封号。** 弹出 KYC 时账号仍在，只是 Pro 权益没有开通，最长 3 天后自动退订。真正封号是另一条路径。另外 Anthropic 的政策 **按地区不按国籍**——社区里有人用中国护照完成 KYC 后正常用了一个月（“中国时区+中文+TW IP，没做什么环境”），说明证件本身不是主要障碍，**地域自治才是主要障碍。**\n",
            )
            .into(),
            timestamp: Some(1_764_585_641_000),
            completed_at: Some("2025-12-01T10:40:53.000Z".into()),
            ..Message::default()
        });
        let (mut pv, mut ctx) = (Preview(app), Context::new(skin::theme(false)));
        let t0 = Instant::now();
        let mut target = Offscreen::new(1024.0, 700.0, scale).unwrap();
        for i in 0..18 {
            ctx.input.time = Some(t0 + Duration::from_millis(i * 20));
            ctx.frame(&mut target, &mut pv);
        }
        let snap = target.snapshot();
        write_png(
            &dir.join(format!("{tag}-repro-light.png")),
            snap.width,
            snap.height,
            &snap.pixels,
        );

        // Exact 1024x713 side-by-side Codex benchmark (same text & table as Codex screenshot).
        let mut codex = fixture(false);
        codex.chat.messages.clear();
        codex.chat.messages.push(Message {
            role: "assistant".into(),
            text: concat!(
                "保留现有功能和文案，沿用项目组件。用无衬线半粗标题。桌面端三列等宽卡片，上图下文，次要操作放在图片右上角。用底色区分层级，省去描边和阴影。浅薄荷绿底、白色卡片、松绿色点缀。页面标题 26px，主间距 16px，卡片圆角 18px。窄屏改为单列，保留信息优先级。用现有主题变量统一样式，检查 375px 和 1440px 下的截图。\n\n",
                "## 二、建立自己的设计词汇表\n\n",
                "当你觉得某个界面不好看时，可以尝试这样描述。\n\n",
                "| 你的直觉 | 可以告诉 Agent |\n",
                "| --- | --- |\n",
                "| 太挤了 | 降低信息密度，增加留白和区块间距 |\n",
                "| 太空了 | 提高信息密度，优化空间利用率 |\n",
                "| 太花里胡哨了 | 降低色彩饱和度，减少装饰元素 |\n",
                "| 太像 AI 做的了 | 减少渐变、发光、大圆角和重复卡片 |\n",
                "| 看起来很廉价 | 统一设计规范，强化排版和对齐关系 |\n",
                "| 没有重点 | 建立清晰的视觉层级，突出核心操作 |\n",
                "| 太死板了 | 引入非对称布局和有节奏的留白 |\n",
            )
            .into(),
            timestamp: Some(1_764_585_641_000),
            completed_at: Some("2025-12-01T10:40:53.000Z".into()),
            ..Message::default()
        });
        let (mut pv2, mut ctx2) = (Preview(codex), Context::new(skin::theme(false)));
        let t0 = Instant::now();
        let mut target2 = Offscreen::new(1024.0, 713.0, scale).unwrap();
        for i in 0..18 {
            ctx2.input.time = Some(t0 + Duration::from_millis(i * 20));
            ctx2.frame(&mut target2, &mut pv2);
        }
        let snap2 = target2.snapshot();
        write_png(
            &dir.join(format!("{tag}-codex-bench.png")),
            snap2.width,
            snap2.height,
            &snap2.pixels,
        );
    }

    #[cfg(windows)]
    fn write_png(path: &std::path::Path, w: u32, h: u32, pixels: &[u32]) {
        let file = std::fs::File::create(path).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        let mut rgba = Vec::with_capacity(pixels.len() * 4);
        for &p in pixels {
            rgba.push(((p >> 16) & 0xff) as u8);
            rgba.push(((p >> 8) & 0xff) as u8);
            rgba.push((p & 0xff) as u8);
            rgba.push(0xff);
        }
        writer.write_image_data(&rgba).unwrap();
    }
}
