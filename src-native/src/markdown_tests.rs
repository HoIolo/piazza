#[cfg(test)]
mod tests {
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
        assert_eq!(stabilize_streaming("第一段\n###"), "第一段\n");
        assert_eq!(
            stabilize_streaming("```rust\nlet a = 1;\n``"),
            "```rust\nlet a = 1;\n"
        );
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
