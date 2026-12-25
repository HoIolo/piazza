# 架构

这份文档写给要改代码的人（以及 agent）。README 讲「能做什么」，这里讲「怎么组织的、为什么这么接」。

## 总览

macOS 与 Windows 统一使用基于 Rust + CPUI 的原生客户端（`src-native/`）：

```
┌─────────────────────────────────┐   JSONL over stdio   ┌──────────────────────┐
│   Rust + CPUI 原生桌面应用       │ ───────────────────▶ │ 内置 Node + Pi SDK   │
│         (src-native/)           │ ◀─────────────────── │ (pi-runtime/*.mjs)   │
└─────────────────────────────────┘                      └──────────────────────┘
                │
                │  127.0.0.1 遥测 / Helper IPC
                ▼
     内置 Cua Driver (ocu-runtime/)
     + macOS OcuOverlayHelper.swift / Windows WinOverlayClient
```

- 应用本身是单个原生进程，直接由 CPUI 绘制界面并管理 Pi worker 子进程、PTY 终端、任务编排数据库及桌面预览助手。
- 每个会话槽位拥有独立的 Pi worker 进程与工作目录；主对话、后台活跃池、侧边聊天、账号授权与任务编排各司其职。
- 嵌入式浏览器标签页通过 `wry` 挂载原生子 WebView（macOS `WKWebView` / Windows `WebView2`），绕过 `frame-ancestors` 限制。

## 目录结构

```
src-native/
├── src/
│   ├── app.rs / view.rs / startup.rs       # 应用生命周期、三栏主壳层与启动预热
│   ├── sidebar*.rs / topbar/               # 项目与会话侧栏、可拖拽顶栏与环境菜单
│   ├── chat*.rs / chat_ui/ / timeline*.rs  # 流式对话、工具分组、Markdown 与时间线
│   ├── composer*.rs / dialogs.rs           # 输入框、@提及、斜杠命令、图片附件与弹窗
│   ├── workspace/ / bottom_terminal*.rs    # 审阅 diff、文件树、wry 浏览器、侧边聊天、PTY 终端
│   ├── settings/                           # 模型、账号、技能、MCP、记忆、主题、Token 用量与系统设置
│   ├── workbench/                          # Super Agent 注意力收件箱、控制台与总控对话 UI
│   ├── computer_use/                       # 桌面操控遥测服务、悬浮预览与跨平台助手桥接
│   ├── computer_use_win*.rs                # Windows 原生叠加层与窗口帧捕获
│   ├── orchestration/                      # Super Agent SQLite 状态机、调度器、Watchdog 与 Outbox
│   ├── worker.rs / worker_process.rs / protocol.rs  # Pi JSONL 协议与子进程生命周期
│   ├── config.rs / data_dir.rs / sessions.rs / usage.rs / memory.rs
│   ├── files.rs / git.rs / external.rs / agent_resources.rs / terminal.rs / shells.rs
│   └── skin*.rs / window_chrome.rs / window_resize.rs
├── design/
│   ├── tokens.css                          # 浅色/深色设计令牌（色板、字号、圆角、间距、动效时长）
│   └── themes/presets{Core,Extra}.json     # 10 套内置主题预设
├── assets/                                 # 角色头像、欢迎插画与吉祥物精灵图
├── icons/                                  # 跨平台应用图标（.icns / .ico / .png）
├── macos/OcuOverlayHelper.swift            # macOS ScreenCaptureKit 窗口预览与权限助手
├── resources/                              # 内置扩展源码（task-plan.ts / ask-user-question.ts）与构建期 staged 运行时
└── vendor/cpui*                            # 内嵌 CPUI 界面与渲染引擎
```

## 任务编排（Super Agent）

`src-native/src/orchestration/` 与 `pi-runtime/orchestration-*.mjs` 完整实现基于 DeepSeek Harness Super-agent 论文的双层自治编排架构：

- **双层 Router / Worker 分工**：Router（`orchestration-router.mjs`）无重工具，结合近期对话、跨会话全局活跃工单视图（`active_ticket_summaries`）与长期记忆（`memory.rs`）做极速分流，可一次并行派发多个只读与隔离编辑工单，或自动将补充要求路由到既有工单邮箱；Worker（`orchestration-worker.mjs`）在独立上下文与隔离工作区中运行。
- **领域模型与 SQLite v6（`super-agent.sql`）**：通过 `host.lock` 单宿主独占 + `tasks.sqlite3` 持久化 `sources`、`triggers`、`threads`、`subscriptions`、`mandates`、`tasks`、`attempts`、`ticket_events` 与 `outbox_effects`。
- **一等授权契约（Mandate）与工作区策略（`workspace_policies`）**：支持「全手动审批 / 平衡自治 / 信任本地验证」三档策略；每个工单签发不可变 `Mandate`（约束权限档位、路径边界、`run_check` 受控校验命令白名单、步数/时长/返工预算与 `can_publish = false`）。
- **隔离工作区与通用验收闭环**：修改类工单对干净 Git 仓库优先使用轻量 `git worktree --detach`（脏工作区自动回退快照副本），支持多编辑工单真并行；通过后进入 `awaitingReview`，支持在「待处理」一键应用补丁（`git apply --check --3way` 预检）或提交至独立分支 `piazza/ticket-<id>`。
- **外部独立 Watchdog（`watchdog.rs`）**：独立定时巡检运行中工单，检测超预算、重复报错与长时无进展，并支持自动纠偏或暂停告警。
- **Outbox 持久化外发（`outbox.rs`）**：事务内落盘并幂等执行记忆沉淀、外部回帖与通知，重启自动恢复。
- **注意力优先桌面交互（`src-native/src/workbench/`）**：侧栏模式开关与顶栏全局待处理状态胶囊，置顶待回答 / 看门狗告警 / 待审批 / 待验收事项。

## 关键设计约束

1. **会话目录名不可反解**：存储路径把 cwd 的 `/` 替换为 `-`（有损变换），因此 `sessions.rs` 始终从 `.jsonl` 首行 header 读取真实 `cwd`。
2. **写配置保留用户手写内容**：`config.rs` 采用 `serde_json` 的 `preserve_order`，写入前读原文件合并、备份 `.bak`、临时文件原子 rename，不打乱键顺序。
3. **跨平台资源解析**：`worker_process.rs` 与 `computer_use/model.rs` 按顺序查找环境变量覆写（`PIAZZA_PI_RUNTIME_DIR` / `PIAZZA_OCU_RUNTIME_DIR`）→ 可执行文件同级 `resources/`（Windows）→ `../Resources/`（macOS `.app` 包）→ 开发期 `src-native/resources/`。
4. **macOS 窗口与桌面操控**：CPUI 在 macOS 上使用 `titlebar_transparent + fullsize_content_view + title_hidden` 保留原生红绿灯，侧栏与顶栏预留红绿灯安全区；`OcuOverlayHelper.swift` 通过 ScreenCaptureKit 输出 JPEG 帧并由 `computer_use` 解码渲染。

## 数据目录

```
~/.piazza/agent/
├── models.json          # provider / model，GUI 与手写共存
├── settings.json        # 主题、默认模型、压缩与重试、项目信任…
├── sessions/            # pi 原生 JSONL，按 cwd 变换后的目录名分桶
├── memory/              # 长期记忆（global/ 与按 cwd 哈希分的项目目录）
├── skills/              # 技能
├── extensions/          # 扩展
└── AGENTS.md            # 全局指令文档
```

`PIAZZA_DATA_DIR` 换根目录，`PIAZZA_MEMORY_DIR` 单独换记忆目录（测试用）。

## 测试与发布

- **Rust 单元与离屏 UI 测试**：`cargo test --manifest-path src-native/Cargo.toml` 覆盖核心后端模块、编排调度、协议解析及 CPUI 离屏渲染交互回归。
- **运行时冒烟**：`npm run smoke:runtime` 验证当前平台内置 Node、Pi SDK、Cua Driver 与 worker 启动。
- **发布**：推一个 `v*` tag，`.github/workflows/release.yml` 在 macOS（Universal DMG）与 Windows（x64 ZIP）上并行构建并上传至 GitHub Release。
