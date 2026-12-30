# Piazza

**pi coding agent 的原生桌面客户端。** 装完双击就能用——安装包内置 Pi SDK、Node.js 与 Cua Driver，不需要另装运行时。

Piazza 以 Rust + CPUI 原生绘制一个 Codex 风格的窗口：左边是项目与会话，中间是对话，右边是审阅、文件、浏览器、侧边聊天和终端；同时支持 Super Agent 多任务编排模式。模型、技能、扩展、MCP 与历史会话都在 `~/.piazza/agent`，与 pi CLI 的配置互不干扰。

> A native desktop client (Rust + CPUI) for the [pi coding agent](https://github.com/earendil-works/pi): bundled runtime, three-pane UI, Super Agent orchestration, and visual editors for models, skills, MCP, memory and project trust. macOS + Windows.

[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows-lightgrey?style=flat-square)](#安装)
[![Release](https://img.shields.io/github/v/release/HoIolo/piazza?style=flat-square)](https://github.com/HoIolo/piazza/releases)
[![License](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)
[![pi](https://img.shields.io/badge/pi-1.6.0-black?style=flat-square)](https://github.com/earendil-works/pi)

<p align="center">
  <img src="docs/screenshot.png" alt="Piazza 主界面：左侧项目与会话，中间对话，右侧工作区" width="100%">
</p>

## 功能

**对话**

- 一次输入就是一轮：过程自动收起，只留最后一份汇报，「耗时 Ns」可展开全过程
- 工具调用与思考各占一行，点开看结果；文件改动聚合成 diff 卡片；图片预览默认折叠并支持灯箱缩放
- 运行中继续输入是**引导**，`⌘Enter` / `Ctrl+Enter` 是**排队**；`Esc` 连按两次才真正停止
- 扩展索取输入时（`ctx.ui.select()` 之类）弹问答卡片，侧栏同步显示「需要用户输入」
- 聊天区左侧的会话刻度：悬停看该轮摘要，点击跳转
- 会话可双击重命名；项目可用本机已装的编辑器打开

**上下文与记忆**

- `@` 同时搜项目文件、技能、提示词模板与历史会话
- 附件支持拖拽、粘贴与选择，图片可直接预览
- 输入框右下角实时显示上下文窗口占用，设置里可调自动压缩、重试与查看每日 Token 消耗明细
- **长期记忆**：按偏好 / 决策 / 避坑 / 流程分类，靠强信号后台补记并定期合并过时条目，也可手动维护

**工作区与编排**

- 项目 → 会话两级侧栏，会话按真实 cwd 归组，支持拖拽排序与调宽
- git 分支列举与切换、worktree 切换与新建、工作区变更行数
- 右侧五个标签：审阅（diff）、文件树、浏览器、侧边聊天、终端；底部亦可独立呼出终端
- 终端是真实 PTY；Windows 上可选 Git Bash 或 WSL
- 浏览器通过 `wry` 嵌入原生子 WebView（macOS WKWebView / Windows WebView2），绕开 `frame-ancestors` 限制
- **任务编排（Super Agent）**：双层 Router / Worker 架构，支持多工单隔离工作区并行执行、独立 Watchdog 监护、待我处理收件箱与一键应用补丁/创建分支

**扩展与系统**

- 技能、提示词模板、MCP、扩展包、`AGENTS.md` 指令文档全部可视化增删改
- 模型配置可视化：provider / model / 上下文窗口与推理档位；写前备份、原子落盘，保留手写字段与键顺序
- 10 套主题预设与自定义配色，浅色/深色同步切换
- 电脑操控：内置 Cua Driver，agent 操作桌面时用浮窗实时预览受控窗口（macOS 需辅助功能与屏幕录制权限）

## 安装

| 平台                           | 产物                           |
| ------------------------------ | ------------------------------ |
| macOS（Intel + Apple Silicon） | `Piazza_x.y.z_universal.dmg`   |
| Windows x64                    | `Piazza_x.y.z_x64-windows.zip` |

从 [Releases](https://github.com/HoIolo/piazza/releases) 下载。目前没有做 Apple 公证与 Windows 代码签名：

- **macOS**：将 `Piazza.app` 拖入 Applications；首次打开需在 Finder 里右键 →「打开」，或执行
  `xattr -dr com.apple.quarantine /Applications/Piazza.app`
- **Windows**：解压运行 `piazza.exe`；SmartScreen 拦截时点「更多信息 → 仍要运行」

## 三分钟上手

1. `⌘O`（Windows：`Ctrl+O`）选一个项目目录
2. 打开 设置 → 模型，添加一个 provider 与模型；订阅账号可走授权登录
3. 在输入框右下角选模型与推理强度，说第一句话
4. `⌘\`（`Ctrl+\`）打开右侧工作区：审阅里看改动，`⌘T`（`Ctrl+T`）开终端

### 快捷键

macOS 用 `⌘`，Windows 用 `Ctrl`。

| 快捷键      | 动作                                  |
| ----------- | ------------------------------------- |
| `⌘K`        | 命令面板 / 搜索会话                   |
| `⌘,`        | 设置                                  |
| `⌘N`        | 新会话                                |
| `⌘O`        | 添加项目                              |
| `⌘B` / `⌘\` | 开关左侧栏 / 右侧工作区               |
| `⌘P`        | 右侧「文件」                          |
| `⌘T`        | 底部终端                              |
| `⌃⇧G`       | 右侧「审阅」                          |
| `Esc`       | 逐层退出（菜单 → 面板 → 设置 → 运行） |

## 数据与配置

| 路径              | 用途                                                                         |
| ----------------- | ---------------------------------------------------------------------------- |
| `~/.piazza/agent` | `models.json`、`settings.json`、`sessions/`、`skills/`、`extensions/`、`mcp` |
| `PIAZZA_DATA_DIR` | 覆盖数据根目录，想并行跑两套配置时用                                         |

- 会话仍是 **pi 原生 JSONL**：想用 CLI 接着聊，把 agent 目录指过去即可
  （`PI_CODING_AGENT_DIR=~/.piazza/agent pi`）。
- 与 `~/.pi/agent` 完全隔离。

### 自定义服务商的请求头

在 **设置 → 模型与账号** 中添加或编辑服务商，展开 **请求头与会话**。

- 使用 [CommandCode](https://commandcode.ai/docs/provider#session-id) 的 OpenAI Completions 或 Anthropic Messages 时，把 **Pi 会话请求头** 设为 **开启** 即可。对应的配置是 `compat.sendSessionAffinityHeaders`。
- 需要指定头名称时，点 **添加会话 ID**，再按服务商要求修改名称。Piazza 在 `headers` 中保存占位符 `{{sessionId}}`，发送请求时填入当前对话的 ID。恢复对话会沿用原 ID，新建对话会生成新 ID。
- 用 **添加请求头** 设置固定值或引用 `$环境变量`。这些头只用于模型请求，拉取模型列表时不会发送。

## 它和 pi 是什么关系

Piazza 不是 pi 的 fork：agent loop、工具、扩展机制、会话格式全部来自 pi，Piazza 只负责原生桌面界面、工作区工具与编排宿主。

```
Rust + CPUI 原生应用 (src-native/)  ──JSONL over stdio──▶  内置 Node.js + Pi SDK (pi-runtime/)
```

- pi 的版本固定在 `pi-runtime/package.json`（当前 `@earendil-works/pi-coding-agent` 1.6.0），
  内置 Node 的版本固定在 `scripts/prepare-pi-runtime.mjs`，两者一起升级、一起测试。
- 界面与宿主逻辑位于 `src-native/src/`；设计令牌与主题位于 `src-native/design/`；agent 运行时位于 `pi-runtime/` 与 `ocu-runtime/`。

数据流、模块职责与实现细节见 [docs/architecture.md](docs/architecture.md)。

## 本地开发与打包

| 依赖                      | 说明                            |
| ------------------------- | ------------------------------- |
| Rust ≥ 1.89               | 编译 `src-native` 原生客户端    |
| Node.js ≥ 22              | 准备内置运行时与运行冒烟脚本    |
| Xcode CLT（仅 macOS）     | 编译 macOS 目标及 Swift 预览助手 |
| MSVC Build Tools（Windows）| 编译 Windows 原生可执行文件     |

```bash
npm run dev:app        # 准备内置运行时并以 Release 模式启动原生客户端
npm run build:native   # 编译当前平台 Release 二进制并汇总 resources/
npm run build:mac      # macOS：打包 Universal Piazza.app 与 .dmg（本地单架构可加 -- --host）
npm test               # 运行 Rust 单元测试与 CPUI 离屏渲染测试
npm run smoke:runtime  # 冒烟验证内置 Node + Pi SDK + Cua Driver 运行时
```

构建输出：
- **macOS**：`dist-native/Piazza.app` 与 `dist-native/out/Piazza_<version>_universal.dmg`
- **Windows**：`src-native/target/release/piazza-native.exe` 与同级 `resources/`

**关于 macOS 签名**：ad-hoc 签名会让 TCC 把每次构建当成新 app，「允许访问文件夹 / 屏幕录制 / 辅助功能」会反复弹窗。`npm run dev:app`（通过 `scripts/run-dev.sh`）与 `npm run build:mac` 会自动从钥匙串挑选可用证书（`Developer ID Application` 优先，其次 `Apple Distribution` / `Apple Development`）为 `com.piazza.app` 签名，授权一次即可长期复用。

首次构建会下载并校验固定版本的 Node.js，再按锁文件安装 Pi SDK 与 Cua Driver。这段逻辑在 `scripts/prepare-pi-runtime.mjs` 与 `scripts/prepare-ocu-runtime.mjs`（跨平台支持 macOS universal `lipo` 与 Windows x64）。

发布走 GitHub Actions：推一个 `v*` tag，`.github/workflows/release.yml` 会在 macOS（universal）与 Windows 上并行编译、冒烟并打包发布。

## 参与贡献

- 动手前先读 [AGENTS.md](AGENTS.md)：动效、设计令牌与校验规范都在那里。
- 提交前请跑完 `npm test`、`npm run build:native`（零警告）与 `npm run smoke:runtime`。

## 致谢

- [pi](https://github.com/earendil-works/pi) —— agent 运行时、RPC 协议与会话格式都来自这里（MIT）
- Codex 桌面版 —— 交互与视觉的参考对象。Piazza 与 OpenAI 无关，也不是官方产品
- [Cua Driver](https://github.com/trycua/cua/tree/main/libs/cua-driver) —— 桌面操控与窗口预览

## License

[MIT](LICENSE)
