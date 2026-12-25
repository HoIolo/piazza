# Piazza 开发与交互规范

本文件约束对 Piazza（原生 Rust + CPUI + Pi Runtime）仓库的所有修改。macOS 与 Windows 统一使用 `src-native` 原生客户端作为唯一标准实现。

## 1. 交互与动效规范（Motion & Transitions）

1. **禁止硬切显隐**：所有浮层、悬浮预览窗、面板、抽屉、弹窗、折叠与展开区域在打开/关闭、展开/收起、状态切换时，必须带平滑过渡动效。
   - 折叠/展开容器优先使用 `ui.reveal_height(...)` 与统一缓动曲线，展开/收起面板与浮层使用 `ui.animate_curve(...)` 驱动高度、透明度与位移，禁止点击后瞬间硬切。
2. **统一复用设计令牌**：颜色、间距、字号、圆角与动效时长统一维护在 `src-native/design/tokens.css`（主题预设在 `src-native/design/themes/presets*.json`），经 `skin` / `skin_tokens` / `skin_motion` 读取，禁止在界面代码中散落硬编码色值或随意时长：
   - 时长：`dur-fast`（`120ms`）、`dur-base`（`180ms`）、`dur-slow`（`280ms`）
   - 缓动：统一复用 `chat_ui::motion::ease` 等缓动函数，并遵循系统无障碍降级（`skin_theme::reduced_motion()`）。
3. **拖拽豁免与跟手性**：
   - 拖拽调整面板宽度、浮窗位置或原生标题栏拖拽窗口期间，必须关闭位移动画/平滑插值，避免指针跟手滞后。
   - 标题栏空白区、标签间隙及静态文案需保留窗口拖拽能力（使用 `window_chrome::drag_titlebar` / `drag_on_move`），同时兼容双击最大化与 macOS 原生红绿灯安全边距。
4. **滚动区卡片与浮层约束**：
   - 悬浮卡片、气泡与弹出菜单必须约束在当前窗口可视区内，超出时内部滚动或自动翻转，禁止溢出裁剪。
   - 被动悬浮提示（tooltip）必须标记 `.passive()`，不抢占焦点、不拦截底层点击与滚动。

## 2. 视觉与样式规范

- 所有界面配色必须通过 `skin::palette(dark)` / `skin::layout()` / `skin_tokens::px(...)` 派生，保证浅色、深色以及 10 套主题预设与自定义强调色同步生效。
- 图标、快捷键提示、文件管理器文案（Finder / 资源管理器）、标题栏与窗口控制按钮需同时兼容 macOS 与 Windows。

## 3. 代码结构原则

- 模块按职责清晰拆分，保持单文件紧凑可读，新增功能同步补充对应的单元或离屏渲染测试。
- 共享后台能力（会话、配置、文件、Git、终端、记忆、Token 用量、任务编排）与 CPUI 原生界面统一位于 `src-native/src/`；内置运行时源码位于 `pi-runtime/` 与 `ocu-runtime/`；macOS 悬浮预览助手位于 `src-native/macos/OcuOverlayHelper.swift`。

## 4. 校验命令

每次修改后按涉及范围执行：
- Rust 单元与离屏 UI 测试：`cargo test --manifest-path src-native/Cargo.toml`
- 零警告发布构建：`npm run build:native`
- 运行时冒烟：`npm run smoke:runtime`
- macOS 打包验证：`npm run build:mac`（快速单架构本地验证可用 `sh scripts/build-mac.sh --host`）
