// Piazza Interactive Workbench, Playable Obsidian Multiplexer,
// Museum Gallery Switcher (Diff / Token / Cua / Local JSONL), and Live Performance Contrast.

const SCENARIOS = {
  refactor: {
    title: '重构 JWT 鉴权中间件并补齐隔离测试',
    user: '帮我把 JWT 校验切到 EdDSA 并加上 jti 防重放检测，顺便跑完回归测试。',
    duration: '耗时 14秒',
    activity: '已运行 1 条命令，编辑 2 个文件，调用 3 次工具',
    ctxPct: 24,
    ctxUsed: '120k',
    tools: [
      { tag: 'read', text: '读取 src/auth/jwt_guard.rs 与 revocation.rs（2 个文件）' },
      { tag: 'edit', text: '更新 src/auth/jwt_guard.rs (+31 -8) 与 jwt_guard_tests.rs (+17 -4)' },
      { tag: 'bash', text: 'cargo test auth::jwt_guard — 14 passed, 0 failed (0.42s)' },
    ],
    reply: '已完成 EdDSA 强算法约束与 <code>jti</code> 重放拦截，并补充了令牌轮换后的回归测试。全部 14 项鉴权测试已通过，右侧「审阅」标签可直接检查逐行 Diff。',
    diff: { files: 2, add: 48, del: 12, wsTab: 'diff' },
    cuaFloat: false,
  },
  audit: {
    title: '并行审计支付回调并发竞态',
    user: '深度扫描 checkout 支付回调链路，检查幂等锁和事务隔离是否存在竞态隐患。',
    duration: '耗时 19秒',
    activity: '已搜索 6 个文件，运行 2 条命令，调用 4 次工具',
    ctxPct: 38,
    ctxUsed: '190k',
    tools: [
      { tag: 'search', text: '定位 6 处支付状态机写入点与 Outbox 投递逻辑' },
      { tag: 'read', text: '检查 orchestration/outbox.rs 与 checkout_webhook.rs' },
      { tag: 'check', text: '构造并发重入用例复现双扣风险，确认加唯一幂等键可根治' },
    ],
    reply: '发现 1 处高危竞态：<code>webhook_confirm</code> 在状态读取与更新之间缺少条件版本号（CAS）。已改为单条 <code>UPDATE ... WHERE version = ?</code> 并复用 Outbox 幂等键，右侧终端已输出复现校验日志。',
    diff: { files: 1, add: 26, del: 6, wsTab: 'term' },
    cuaFloat: false,
  },
  cua: {
    title: '操控桌面浏览器验证响应布局',
    user: '用电脑操控打开预览窗口，依次点击主题切换与命令面板，确认无溢出和遮挡。',
    duration: '耗时 11秒',
    activity: '已使用 computer_use 集成运行 3 步操作，查看 2 张图像',
    ctxPct: 31,
    ctxUsed: '155k',
    tools: [
      { tag: 'cua', text: 'Cua Driver 锁定目标窗口 · ScreenCaptureKit 实时推流已连接' },
      { tag: 'click', text: '切换主题 Tokyo Night → 校验色板对比度 ≥ 7.2:1' },
      { tag: 'verify', text: '触发 ⌘K 命令面板并截图归档（默认折叠，点击可灯箱放大）' },
    ],
    reply: '已完成 3 轮界面实操巡检：右上角「操作预览」实时捕获受控画面，所有浮层均严格约束在可视区内且无裁剪。右侧「桌面预览」已同步最新控制轨迹。',
    diff: { files: 0, add: 0, del: 0, wsTab: 'cua' },
    cuaFloat: true,
  },
  usage: {
    title: '修复设置中 Token 图悬浮明细',
    user: '设置里的 Token 消耗柱状图悬浮时看不到明细，帮我补上单日输入、输出、缓存命中和成本提示。',
    duration: '耗时 16秒',
    activity: '已运行 2 条命令，编辑 2 个文件，通过 200 项离屏回归测试',
    ctxPct: 18,
    ctxUsed: '90k',
    tools: [
      { tag: 'read', text: '定位 settings/usage_chart.rs 中的柱条 hit-test 逻辑' },
      { tag: 'edit', text: '新增 .passive() 悬浮明细浮层，自动约束在窗口边界内' },
      { tag: 'bash', text: 'cargo test --locked usage — 200 passed, 0 failed' },
    ],
    reply: '已为 14 日堆叠柱状图补齐实时悬浮明细（含输入 / 输出 / 缓存命中率与估算费用），并标记 <code>.passive()</code> 确保不阻塞滚轮与点击。',
    diff: { files: 2, add: 64, del: 9, wsTab: 'diff' },
    cuaFloat: false,
  },
};

const TREE_DATA = [
  {
    name: 'src-native', dir: true, open: true, children: [
      {
        name: 'src', dir: true, open: true, children: [
          { name: 'app.rs', ext: '6.1 KB' },
          { name: 'window_chrome.rs', ext: '5.4 KB' },
          {
            name: 'orchestration', dir: true, open: false, children: [
              { name: 'engine.rs', ext: '11.2 KB' },
              { name: 'watchdog.rs', ext: '8.7 KB' },
              { name: 'super-agent.sql', ext: '4.3 KB' },
            ],
          },
          {
            name: 'computer_use', dir: true, open: false, children: [
              { name: 'helper.rs', ext: '3.2 KB' },
              { name: 'helper_events.rs', ext: '4.8 KB' },
            ],
          },
        ],
      },
      { name: 'design/tokens.css', ext: '12.4 KB' },
      { name: 'macos/OcuOverlayHelper.swift', ext: '26.8 KB' },
    ],
  },
  {
    name: 'pi-runtime', dir: true, open: false, children: [
      { name: 'worker.mjs', ext: '9.4 KB' },
      { name: 'orchestration-router.mjs', ext: '7.1 KB' },
      { name: 'usage-log.mjs', ext: '3.8 KB' },
    ],
  },
  { name: 'AGENTS.md', ext: '2.1 KB' },
  { name: 'package.json', ext: '0.6 KB' },
];

const MUX_MISSIONS = {
  auth: {
    router: '已自动拆解为 3 条独立任务，各自在隔离副本中同时推进',
    mergeCmd: '共修改 2 个文件（+48 -12），全部测试通过，随时可合入',
    branch: 'feat/login-security',
    lanes: [
      {
        id: '任务 01 · 写功能',
        title: '升级登录鉴权与防重放校验',
        wt: '独立代码副本 · 不动主分支',
        mandate: '修改权限：仅限鉴权目录',
        steps: [
          '自动创建独立代码副本，保护当前主分支',
          '修改登录校验逻辑与过期令牌拦截 (+31 -8)',
          '补齐边界测试用例 (+17 -4)',
          '✓ 14 项登录安全测试全部通过',
        ],
      },
      {
        id: '任务 02 · 查隐患',
        title: '全仓排查登录与刷新接口漏洞',
        wt: '只读排查模式 · 不干扰写码',
        mandate: '权限：只读检查，零改动风险',
        steps: [
          '扫描全部 19 个认证相关接口',
          '检查并发刷新令牌时的锁顺序',
          '核对错误日志是否泄露敏感字段',
          '✓ 未发现高危隐患，简报已发收件箱',
        ],
      },
      {
        id: '任务 03 · 跑验证',
        title: '全量构建与自动回归验证',
        wt: '独立验证环境',
        mandate: '自动校验：单元测试 + 启动冒烟',
        steps: [
          '运行项目全量单元测试',
          '200 项测试全部通过 · 0 失败',
          '校验客户端启动与核心功能正常',
          '✓ 无代码冲突，准备就绪等待验收',
        ],
      },
    ],
  },
  release: {
    router: '识别为跨端改造任务 → 自动拆分「界面迁移」「旧引用清理」「双端构建验证」同时进行',
    mergeCmd: '跨端改造完成，macOS & Windows 均零警告编译通过',
    branch: 'feat/native-release',
    lanes: [
      {
        id: '任务 01 · 改代码',
        title: '收口核心模块并完善双端构建',
        wt: '独立代码副本 · 不动主分支',
        mandate: '修改权限：项目核心代码',
        steps: [
          '整理公共逻辑与主题资源目录',
          '更新 macOS 双架构打包脚本',
          '修复桌面实时画面帧解码细节',
          '✓ 本地编译通过（0 警告）',
        ],
      },
      {
        id: '任务 02 · 查遗漏',
        title: '全仓扫描过期引用与权限配置',
        wt: '只读排查模式 · 不干扰写码',
        mandate: '权限：只读检查，零改动风险',
        steps: [
          '检查是否残留旧版配置和失效路径',
          '核对 macOS 权限与签名标识一致',
          '检查跨平台脚本换行与可执行权限',
          '✓ 全部检查通过，无遗留项',
        ],
      },
      {
        id: '任务 03 · 跑验证',
        title: '验证内置运行环境与安装包',
        wt: '独立验证环境',
        mandate: '自动校验：环境自检 + 打包验证',
        steps: [
          '校验内置运行环境完整可用',
          '桌面操控能力自检通过',
          '正式版构建零警告完成',
          '✓ 可以安心发版',
        ],
      },
    ],
  },
  perf: {
    router: '识别为性能优化任务 → 自动拆分「滚动加速」「内存排查」「回归验证」同时推进',
    mergeCmd: '长对话渲染耗时下降 71%，内存稳定 35 MB，无任何回归',
    branch: 'perf/smooth-scroll',
    lanes: [
      {
        id: '任务 01 · 写优化',
        title: '优化千行长对话滚动缓存',
        wt: '独立代码副本 · 不动主分支',
        mandate: '修改权限：聊天列表模块',
        steps: [
          '定位 1,200 轮长对话的排版瓶颈',
          '缓存已测量高度，避免重复计算',
          '优化悬浮提示边界防溢出',
          '✓ 帧耗时从 4.8ms 降至 1.4ms (-71%)',
        ],
      },
      {
        id: '任务 02 · 查内存',
        title: '检查后台闲置占用与动画回收',
        wt: '只读排查模式 · 不干扰写码',
        mandate: '权限：只读检查，零改动风险',
        steps: [
          '检查桌宠动画静止时是否停帧',
          '核对多会话切换后资源是否释放',
          '确认后台静置 CPU 保持 0%',
          '✓ 常驻内存稳定在 35 MB',
        ],
      },
      {
        id: '任务 03 · 跑验证',
        title: '补齐长对话滚窗自动化测试',
        wt: '独立验证环境',
        mandate: '自动校验：界面回归测试',
        steps: [
          '新增上滑加载历史记录测试用例',
          '校验回到底部锚点不跳动',
          '运行全部界面与逻辑回归测试',
          '✓ 200/200 全部通过，随时合入',
        ],
      },
    ],
  },
};

const LOCAL_FILES = {
  models: `// ~/.piazza/agent/models.json
// 写入前自动备份 .bak，preserve_order 严格保留用户手写键顺序
{
  "providers": {
    "anthropic": {
      "api": "anthropic-messages",
      "models": [
        { "id": "claude-sonnet-4-6", "contextWindow": 200000, "reasoning": true }
      ]
    },
    "deepseek": {
      "api": "openai-completions",
      "baseUrl": "https://api.deepseek.com/v1",
      "models": [
        { "id": "deepseek-reasoner", "contextWindow": 128000, "reasoning": true }
      ]
    }
  }
}`,
  settings: `// ~/.piazza/agent/settings.json
{
  "theme": "system",
  "fontSize": "default",
  "appearance": {
    "preset": "tokyo-night",
    "accent": "#143bd6",
    "contrast": 50
  },
  "projectTrust": "balanced",
  "computerUse": { "enabled": true, "visualCursor": true },
  "autoCompact": true
}`,
  session: `// ~/.piazza/agent/sessions/<cwd-bucket>/2026-12-25.jsonl
// 100% 原生 Pi JSONL 格式：一条环境变量即可用 pi CLI 接续同一会话
{"type":"session","version":3,"id":"sess_01j","cwd":"/Users/dev/piazza"}
{"type":"message","timestamp":1798126012000,"message":{"role":"user","content":"重构 JWT 校验..."}}
{"type":"message","timestamp":1798126026410,"message":{"role":"assistant","stopReason":"stop","usage":{"input":5998,"output":1240,"cacheRead":94200}}}
{"type":"session_info","name":"重构 JWT 鉴权中间件并补齐隔离测试"}`,
  memory: `# ~/.piazza/agent/memory/projects/<hash>/decisions.md
---
category: decision
confidence: high
---

- macOS 与 Windows 统一使用 src-native 原生客户端（Rust + CPUI）。
- 修改类编排工单对干净 Git 仓库优先使用 git worktree --detach。
- 写配置保留原键顺序并先生成 .bak 备份后原子落盘。`,
  agents: `# ~/.piazza/agent/AGENTS.md（全局指令，可在设置中可视化编辑）

## 工程规范
1. 所有浮层与面板显隐必须使用平滑过渡动效，禁止硬切。
2. 颜色、圆角与动效时长统一复用 tokens.css 设计令牌。
3. 每次代码修改后按影响范围运行：
   - cargo test --manifest-path src-native/Cargo.toml
   - npm run build:native && npm run smoke:runtime`,
};

// =========================================================================
// REAL PIAZZA RED PANDA SPRITE ANIMATOR (ON COMPOSER)
// =========================================================================
export function initMascot() {
  const canvas = document.getElementById('mascot-canvas');
  const btn = document.getElementById('mascot-perch');
  if (!canvas || !btn) return { setTyping: () => {}, celebrate: () => {} };

  const ctx = canvas.getContext('2d');
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const clips = {
    rest: { src: 'assets/pet-rest.png', count: 1, fps: 1, img: null },
    idle: { src: 'assets/pet-idle.png', count: 20, fps: 12, img: null },
    type: { src: 'assets/pet-type.png', count: 14, fps: 14, img: null },
    joy: { src: 'assets/pet-joy.png', count: 22, fps: 16, img: null },
  };
  for (const k of Object.keys(clips)) {
    const img = new Image();
    img.src = clips[k].src;
    clips[k].img = img;
  }

  let state = 'idle';
  let frame = 0;
  let lastTick = 0;
  let joyUntil = 0;
  let typingUntil = 0;
  let blinkCooldown = performance.now() + 2600;

  const drawFrame = (clipName, idx) => {
    const clip = clips[clipName];
    if (!clip?.img?.complete || !clip.img.naturalWidth) return;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(clip.img, (idx % clip.count) * 192, 0, 192, 96, 0, 0, canvas.width, canvas.height);
  };

  const loop = (now) => {
    if (reduced) { drawFrame('rest', 0); return; }
    if (now < joyUntil) {
      if (state !== 'joy') { state = 'joy'; frame = 0; }
    } else if (now < typingUntil) {
      if (state !== 'type') { state = 'type'; frame = 0; }
    } else if (state !== 'idle' && state !== 'rest') {
      state = 'rest'; frame = 0; blinkCooldown = now + 2400;
    }
    if (state === 'rest' && now > blinkCooldown) { state = 'idle'; frame = 0; }

    const clip = clips[state];
    if (now - lastTick >= 1000 / clip.fps) {
      lastTick = now;
      drawFrame(state, frame++);
      if (state === 'idle' && frame >= clip.count) {
        state = 'rest'; frame = 0; blinkCooldown = now + 2600 + Math.random() * 2500;
      } else if (frame >= clip.count) {
        frame = 0;
      }
    }
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);

  const celebrate = () => { joyUntil = performance.now() + 1500; };
  const setTyping = (ms = 2400) => { typingUntil = performance.now() + ms; };
  btn.addEventListener('click', celebrate);
  return { setTyping, celebrate };
}

// =========================================================================
// INTERACTIVE 3-PANE DESKTOP WORKBENCH
// =========================================================================
export function initDesktopSimulator(mascot) {
  const scrollEl = document.getElementById('sim-chat-scroll');
  const titleEl = document.getElementById('sim-session-title');
  const ctxArc = document.getElementById('sim-ctx-arc');
  const ctxPctEl = document.getElementById('sim-ctx-pct');
  const ctxTokensEl = document.getElementById('sim-ctx-tokens');
  const cuaFloat = document.getElementById('sim-cua-float');
  const cuaClose = document.getElementById('sim-cua-close');
  const inputEl = document.getElementById('sim-input');
  const sendBtn = document.getElementById('sim-send-btn');
  const appBody = document.getElementById('app-body');
  const toggleRight = document.getElementById('sim-toggle-right');
  let activeRunId = 0;

  const setContextPct = (pct, usedText) => {
    const circ = 45.24;
    const clamped = Math.max(4, Math.min(96, pct));
    if (ctxArc) ctxArc.style.strokeDashoffset = String((circ * (1 - clamped / 100)).toFixed(2));
    if (ctxPctEl) ctxPctEl.textContent = `${clamped}%`;
    if (ctxTokensEl) ctxTokensEl.textContent = `已用 ${usedText || `${Math.round(clamped * 5)}k`} 标记，共 500k`;
  };

  const selectWorkspaceTab = (name) => {
    document.querySelectorAll('.ws-tab').forEach((b) => b.classList.toggle('active', b.dataset.ws === name));
    document.querySelectorAll('.ws-pane').forEach((p) => p.classList.toggle('active', p.dataset.wsPane === name));
  };

  const switchMode = (mode) => {
    document.querySelectorAll('.mode-seg-btn').forEach((b) => {
      const on = b.dataset.simMode === mode;
      b.classList.toggle('active', on);
      b.setAttribute('aria-selected', String(on));
    });
    document.getElementById('sim-chat-view')?.classList.toggle('active', mode === 'chat');
    document.getElementById('sim-agent-view')?.classList.toggle('active', mode === 'agent');
    if (mode === 'agent') replayTickets();
  };

  const setCuaFloat = (show) => {
    if (cuaFloat) cuaFloat.hidden = !show;
    scrollEl?.classList.toggle('has-cua-float', !!show);
  };
  cuaClose?.addEventListener('click', () => setCuaFloat(false));

  const renderScenario = (key, customPrompt = null, instant = false) => {
    const runId = ++activeRunId;
    const sc = SCENARIOS[key] || SCENARIOS.refactor;
    switchMode('chat');
    if (titleEl) titleEl.textContent = customPrompt ? customPrompt.slice(0, 28) : sc.title;
    setCuaFloat(Boolean(sc.cuaFloat && !customPrompt));
    document.querySelectorAll('.sb-thread').forEach((el, idx) => {
      const match = el.dataset.scenario === key && !customPrompt && !(key === 'audit' && idx > 3);
      el.classList.toggle('active', match);
    });
    if (!scrollEl) return;
    scrollEl.innerHTML = '';

    const userEl = document.createElement('div');
    userEl.className = 'msg-user';
    userEl.textContent = customPrompt || sc.user;
    scrollEl.appendChild(userEl);

    const statusBtn = document.createElement('button');
    statusBtn.type = 'button';
    statusBtn.className = 'turn-status-btn';
    statusBtn.textContent = instant ? `${sc.duration} ⌄` : '正在思考 · 1秒 ⌃';
    scrollEl.appendChild(statusBtn);

    const processEl = document.createElement('div');
    processEl.className = instant ? 'process-panel collapsed' : 'process-panel';
    scrollEl.appendChild(processEl);

    const toggleProcess = () => {
      const collapsed = processEl.classList.toggle('collapsed');
      statusBtn.textContent = `${sc.duration} ${collapsed ? '⌄' : '⌃'}`;
    };
    statusBtn.addEventListener('click', toggleProcess);

    const tools = customPrompt
      ? [
          { tag: 'router', text: '检索当前项目索引与长期记忆（3 条相关上下文）' },
          { tag: 'edit', text: '生成隔离补丁并在 worktree 中执行受控验证' },
          { tag: 'check', text: 'cargo test --locked — 全部断言通过' },
        ]
      : sc.tools;

    const replyText = customPrompt
      ? `已针对「${customPrompt.replace(/[<>&]/g, '')}」完成分析与实现：改动已隔离校验并通过回归测试，可在右侧工作区审阅 Diff 或切入「任务编排」并行派发子工单。`
      : sc.reply;

    const appendAnswer = () => {
      const ansEl = document.createElement('div');
      ansEl.className = 'msg-assistant';
      const p = document.createElement('p');
      p.innerHTML = replyText;
      ansEl.appendChild(p);

      const actBtn = document.createElement('button');
      actBtn.type = 'button';
      actBtn.className = 'msg-activity-btn';
      actBtn.innerHTML = `<span>&lt;/&gt;</span><span>${sc.activity}</span>`;
      actBtn.addEventListener('click', toggleProcess);
      ansEl.appendChild(actBtn);

      const acts = document.createElement('div');
      acts.className = 'msg-actions';
      acts.innerHTML = `
        <span title="复制"><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><rect width="13" height="13" x="9" y="9" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg></span>
        <span title="从此分叉"><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><circle cx="6" cy="6" r="2.5"/><circle cx="18" cy="6" r="2.5"/><circle cx="6" cy="18" r="2.5"/><path d="M6 8.5v7"/><path d="M18 8.5a6 6 0 0 1-6 6H6"/></svg></span>
      `;
      ansEl.appendChild(acts);

      if (sc.diff.files > 0) {
        const card = document.createElement('div');
        card.className = 'diff-summary-card';
        card.innerHTML = `
          <div>已编辑 <strong>${sc.diff.files}</strong> 个文件 <em class="diff-plus">+${sc.diff.add}</em> <em class="diff-minus">-${sc.diff.del}</em></div>
          <button class="diff-open-btn" type="button">审阅变更 →</button>
        `;
        card.querySelector('.diff-open-btn')?.addEventListener('click', () => {
          appBody?.classList.remove('ws-hidden');
          toggleRight?.classList.add('active');
          selectWorkspaceTab(sc.diff.wsTab || 'diff');
        });
        ansEl.appendChild(card);
      }
      scrollEl.appendChild(ansEl);
      selectWorkspaceTab(sc.diff.wsTab || 'diff');
      setContextPct(sc.ctxPct, sc.ctxUsed);
      scrollEl.scrollTop = scrollEl.scrollHeight;
    };

    if (instant) {
      for (const t of tools) {
        const row = document.createElement('div');
        row.className = 'tool-line';
        row.innerHTML = `<span class="tool-pill">${t.tag}</span><span>${t.text}</span>`;
        processEl.appendChild(row);
      }
      appendAnswer();
      return;
    }

    mascot.setTyping(2400);
    setContextPct(Math.max(8, sc.ctxPct - 10));
    tools.forEach((t, idx) => {
      setTimeout(() => {
        if (runId !== activeRunId) return;
        const row = document.createElement('div');
        row.className = 'tool-line';
        row.innerHTML = `<span class="tool-pill">${t.tag}</span><span>${t.text}</span>`;
        processEl.appendChild(row);
        statusBtn.textContent = `正在思考 · ${(idx + 1) * 4}秒 ⌃`;
        setContextPct(sc.ctxPct - (tools.length - idx - 1) * 4);
        scrollEl.scrollTop = scrollEl.scrollHeight;
      }, 240 + idx * 380);
    });

    setTimeout(() => {
      if (runId !== activeRunId) return;
      statusBtn.textContent = `${sc.duration} ⌄`;
      processEl.classList.add('collapsed');
      appendAnswer();
    }, 240 + tools.length * 380 + 200);
  };

  document.querySelectorAll('.mode-seg-btn').forEach((b) => b.addEventListener('click', () => switchMode(b.dataset.simMode)));
  document.querySelectorAll('.sb-thread').forEach((el) => el.addEventListener('click', () => renderScenario(el.dataset.scenario)));
  document.getElementById('sim-open-board')?.addEventListener('click', () => switchMode('agent'));
  document.getElementById('sim-new-chat')?.addEventListener('click', () => {
    switchMode('chat');
    inputEl?.focus();
  });
  document.getElementById('sim-jump-diff')?.addEventListener('click', () => {
    appBody?.classList.remove('ws-hidden');
    toggleRight?.classList.add('active');
    selectWorkspaceTab('diff');
  });
  document.getElementById('sim-jump-term')?.addEventListener('click', () => {
    appBody?.classList.remove('ws-hidden');
    toggleRight?.classList.add('active');
    selectWorkspaceTab('term');
  });

  // Authentic Trust Picker & Model Picker Cycling
  const trustStates = ['始终信任', '平衡自治', '严格确认'];
  let trustIdx = 0;
  const trustLabel = document.getElementById('sim-trust-label');
  document.getElementById('sim-trust-btn')?.addEventListener('click', () => {
    trustIdx = (trustIdx + 1) % trustStates.length;
    if (trustLabel) trustLabel.textContent = trustStates[trustIdx];
  });

  const modelStates = [
    ['Claude Sonnet', '最高'],
    ['DeepSeek Flash', '最高'],
    ['GPT-5.4', '高'],
  ];
  let modelIdx = 0;
  const modelName = document.getElementById('sim-model-name');
  const modelEffort = document.getElementById('sim-model-effort');
  document.getElementById('sim-model-btn')?.addEventListener('click', () => {
    modelIdx = (modelIdx + 1) % modelStates.length;
    if (modelName) modelName.textContent = modelStates[modelIdx][0];
    if (modelEffort) modelEffort.textContent = modelStates[modelIdx][1];
  });

  const submitCustom = () => {
    const val = inputEl?.value.trim();
    if (!val) { renderScenario('refactor'); return; }
    inputEl.value = '';
    renderScenario('refactor', val);
  };
  sendBtn?.addEventListener('click', submitCustom);
  inputEl?.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); submitCustom(); } });

  toggleRight?.addEventListener('click', () => {
    const hidden = appBody?.classList.toggle('ws-hidden');
    toggleRight.classList.toggle('active', !hidden);
  });
  document.querySelectorAll('.ws-tab').forEach((b) => b.addEventListener('click', () => selectWorkspaceTab(b.dataset.ws)));

  const treeEl = document.getElementById('sim-file-tree');
  const FOLDER_SVG = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="#d98a1c" stroke-width="1.8" style="flex-shrink:0"><path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/></svg>`;
  const FILE_SVG = `<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" style="flex-shrink:0;opacity:.6"><path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/></svg>`;
  const renderTree = () => {
    if (!treeEl) return;
    treeEl.innerHTML = '';
    const walk = (nodes, depth) => {
      for (const n of nodes) {
        const row = document.createElement('button');
        row.type = 'button';
        row.className = 'tree-row';
        row.style.paddingLeft = `${6 + depth * 14}px`;
        row.innerHTML = `<span style="opacity:.45;width:10px;font-size:10px">${n.dir ? (n.open ? '▾' : '▸') : ''}</span>${n.dir ? FOLDER_SVG : FILE_SVG}<span>${n.name}</span>${n.ext ? `<span class="t-ext">${n.ext}</span>` : ''}`;
        row.addEventListener('click', () => {
          if (n.dir) { n.open = !n.open; renderTree(); }
          else selectWorkspaceTab('diff');
        });
        treeEl.appendChild(row);
        if (n.dir && n.open && n.children) walk(n.children, depth + 1);
      }
    };
    walk(TREE_DATA, 0);
  };
  renderTree();

  const termOut = document.getElementById('sim-term-out');
  const TERM_REPLIES = {
    'git status -s': ['M  src-native/src/window_chrome.rs', 'M  src-native/src/computer_use/mod.rs', '✓ 工作区干净，可随时创建隔离 worktree'],
    'cargo test': ['   Running unittests src/main.rs', '   test result: ok. 200 passed; 0 failed (2.41s)'],
    'pi --version': ['@earendil-works/pi-coding-agent 1.6.0 (bundled Node v22.22.3)'],
  };
  document.querySelectorAll('.ws-term-btns button').forEach((btn) => {
    btn.addEventListener('click', () => {
      if (!termOut) return;
      const cmd = btn.dataset.tcmd;
      const head = document.createElement('div');
      head.innerHTML = `<span class="tp">~/piazza</span> $ ${cmd}`;
      termOut.appendChild(head);
      for (const l of TERM_REPLIES[cmd] || ['ok']) {
        const d = document.createElement('div');
        d.className = l.includes('ok') || l.includes('✓') ? 'tok' : 'tm';
        d.textContent = l;
        termOut.appendChild(d);
      }
      termOut.scrollTop = termOut.scrollHeight;
    });
  });

  const ticketGrid = document.getElementById('sim-ticket-grid');
  let ticketRun = 0;
  const replayTickets = () => {
    if (!ticketGrid) return;
    const id = ++ticketRun;
    const tickets = [
      { id: '#104', title: '升级登录鉴权并补齐防重放测试', meta: '独立代码副本 · 仅改鉴权目录', pct: 35, target: 100 },
      { id: '#105', title: '全仓排查登录接口与日志脱敏隐患', meta: '只读排查 · 不影响写码', pct: 48, target: 100 },
      { id: '#106', title: '自动跑完全量单元测试与界面校验', meta: '自动验证 · 零冲突检查', pct: 24, target: 88 },
    ];
    const draw = () => {
      ticketGrid.innerHTML = tickets.map((t) => `
        <div class="ticket-card">
          <div class="ticket-head">
            <div><span class="ticket-id">${t.id}</span><strong>${t.title}</strong></div>
            <span class="ticket-state ${t.pct >= 100 ? 'done' : 'running'}">${t.pct >= 100 ? '待验收 ✓' : `进行中 ${t.pct}%`}</span>
          </div>
          <div class="ticket-meta">${t.meta}</div>
          <div class="ticket-bar"><div class="ticket-fill" style="width:${t.pct}%"></div></div>
        </div>
      `).join('');
    };
    draw();
    const step = setInterval(() => {
      if (id !== ticketRun) { clearInterval(step); return; }
      let moving = false;
      for (const t of tickets) {
        if (t.pct < t.target) { t.pct = Math.min(t.target, t.pct + 15); moving = true; }
      }
      draw();
      if (!moving) clearInterval(step);
    }, 340);
  };
  document.getElementById('agent-replay-btn')?.addEventListener('click', replayTickets);

  const inboxApply = document.getElementById('inbox-apply-btn');
  const inboxBranch = document.getElementById('inbox-branch-btn');
  inboxApply?.addEventListener('click', () => {
    inboxApply.textContent = '✓ 已安全合并到工作区';
    mascot.celebrate();
    setTimeout(() => { inboxApply.textContent = '一键合并改动'; }, 2400);
  });
  inboxBranch?.addEventListener('click', () => {
    inboxBranch.textContent = '✓ 已保存为 feat/login-security';
    setTimeout(() => { inboxBranch.textContent = '存为新分支'; }, 2400);
  });

  renderScenario('refactor', null, true);
  return { renderScenario, switchMode, selectWorkspaceTab };
}

// =========================================================================
// CHAPTER 1: PLAYABLE OBSIDIAN MULTIPLEXER
// =========================================================================
export function initWorktreeMultiplexer() {
  const lanesEl = document.getElementById('mux-lanes');
  const routerMsg = document.getElementById('mux-router-msg');
  const wdState = document.getElementById('mux-wd-state');
  const mergeTag = document.getElementById('mux-merge-tag');
  const mergeCmd = document.getElementById('mux-merge-cmd');
  const applyBtn = document.getElementById('mux-apply-btn');
  const branchBtn = document.getElementById('mux-branch-btn');
  if (!lanesEl) return { dispatch: () => {} };

  let currentMission = 'auth';
  let runSeq = 0;

  const dispatch = (missionKey = currentMission, instant = false) => {
    currentMission = missionKey;
    const seq = ++runSeq;
    const m = MUX_MISSIONS[missionKey] || MUX_MISSIONS.auth;

    document.querySelectorAll('#mux-missions .mux-m-btn').forEach((b) => {
      b.classList.toggle('active', b.dataset.mission === missionKey);
    });
    if (routerMsg) routerMsg.textContent = m.router;
    if (mergeCmd) mergeCmd.textContent = m.mergeCmd;
    if (wdState) wdState.textContent = instant ? '3 条任务全部完成 · 代码无冲突' : '3 条任务正在隔离副本中并行推进…';
    if (mergeTag) mergeTag.textContent = instant ? '验证通过 · 无冲突 ✓' : '并行执行中…';

    const state = m.lanes.map((lane) => ({
      ...lane,
      shown: instant ? lane.steps.length : 1,
      pct: instant ? 100 : 22,
    }));

    const paint = () => {
      lanesEl.innerHTML = state.map((l) => {
        const done = l.pct >= 100;
        const lines = l.steps.slice(0, l.shown).map((line) => {
          const cls = line.startsWith('✓') ? 'ok' : line.startsWith('$') ? '' : 'dim';
          return `<div class="${cls}">${line}</div>`;
        }).join('');
        return `
          <div class="mux-lane">
            <div class="lane-head">
              <span class="lane-id">${l.id}</span>
              <span class="lane-status ${done ? 'done' : ''}">${done ? '已完成 ✓' : `进度 ${l.shown}/${l.steps.length}`}</span>
            </div>
            <div class="lane-title">${l.title}</div>
            <div class="lane-wt">${l.wt}</div>
            <div class="lane-bar"><div class="lane-fill" style="width:${l.pct}%"></div></div>
            <div class="lane-log">${lines}</div>
            <div class="lane-mandate"><span>${l.mandate}</span><span>${l.pct}%</span></div>
          </div>
        `;
      }).join('');
    };

    paint();
    if (instant) return;

    const timer = setInterval(() => {
      if (seq !== runSeq) { clearInterval(timer); return; }
      let allDone = true;
      for (const l of state) {
        if (l.shown < l.steps.length) {
          l.shown += 1;
          l.pct = Math.min(100, Math.round((l.shown / l.steps.length) * 100));
          if (l.pct < 100) allDone = false;
        }
      }
      paint();
      if (allDone) {
        clearInterval(timer);
        if (wdState) wdState.textContent = '3 条任务全部完成 · 代码无冲突';
        if (mergeTag) mergeTag.textContent = '验证通过 · 无冲突 ✓';
      }
    }, 480);
  };

  document.querySelectorAll('#mux-missions .mux-m-btn').forEach((b) => {
    b.addEventListener('click', () => dispatch(b.dataset.mission, false));
  });
  document.getElementById('mux-dispatch-btn')?.addEventListener('click', () => dispatch(currentMission, false));
  applyBtn?.addEventListener('click', () => {
    applyBtn.textContent = '✓ 已安全合并到当前工作区';
    setTimeout(() => { applyBtn.textContent = '一键合并改动'; }, 2400);
  });
  branchBtn?.addEventListener('click', () => {
    const br = (MUX_MISSIONS[currentMission] || MUX_MISSIONS.auth).branch;
    branchBtn.textContent = `✓ 已存为分支 ${br}`;
    setTimeout(() => { branchBtn.textContent = '存为新分支'; }, 2400);
  });

  dispatch('auth', true);
  return { dispatch };
}

// =========================================================================
// CHAPTER 2: MUSEUM GALLERY SWITCHER (DIFF / TOKEN / CUA / LOCAL)
// =========================================================================
export function initGalleryShowcase() {
  const tabs = [...document.querySelectorAll('#gal-switcher .gal-tab')];
  const panels = [...document.querySelectorAll('[data-spec-panel]')];

  const selectPlate = (key) => {
    tabs.forEach((b) => {
      const on = b.dataset.plate === key;
      b.classList.toggle('active', on);
      b.setAttribute('aria-selected', String(on));
    });
    panels.forEach((p) => p.classList.toggle('active', p.dataset.specPanel === key));
  };
  tabs.forEach((b) => b.addEventListener('click', () => selectPlate(b.dataset.plate)));
  selectPlate('diff');

  // Interactive 14-day Token Usage Chart
  const barsEl = document.getElementById('usage-bars');
  const readoutEl = document.getElementById('usage-readout');
  if (barsEl && readoutEl) {
    const data = [
      { d: '12', cache: 310, inp: 95, out: 48 },
      { d: '13', cache: 420, inp: 112, out: 64 },
      { d: '14', cache: 260, inp: 84, out: 41 },
      { d: '15', cache: 580, inp: 145, out: 82 },
      { d: '16', cache: 490, inp: 120, out: 71 },
      { d: '17', cache: 670, inp: 168, out: 96 },
      { d: '18', cache: 380, inp: 92, out: 54 },
      { d: '19', cache: 740, inp: 194, out: 118 },
      { d: '20', cache: 620, inp: 158, out: 89 },
      { d: '21', cache: 830, inp: 210, out: 126 },
      { d: '22', cache: 540, inp: 136, out: 77 },
      { d: '23', cache: 790, inp: 185, out: 110 },
      { d: '24', cache: 920, inp: 224, out: 142 },
      { d: '25', cache: 860, inp: 198, out: 128 },
    ];
    const maxTotal = Math.max(...data.map((x) => x.cache + x.inp + x.out));

    const showDay = (item, idx) => {
      const total = item.cache + item.inp + item.out;
      const hitRate = Math.round((item.cache / (item.cache + item.inp)) * 100);
      const cost = ((item.inp * 3 + item.out * 15 + item.cache * 0.3) / 1000).toFixed(2);
      readoutEl.innerHTML = `
        <strong style="color:var(--sapphire)">12月${item.d}日 · 总计 ${(total / 1000).toFixed(2)}M tokens</strong><br />
        缓存命中 <strong>${item.cache}k (${hitRate}%)</strong> · 输入 ${item.inp}k · 输出 ${item.out}k · 估算 $${cost}
      `;
      barsEl.querySelectorAll('.u-col').forEach((c, i) => c.classList.toggle('active', i === idx));
    };

    data.forEach((item, idx) => {
      const total = item.cache + item.inp + item.out;
      const pctH = Math.max(16, Math.round((total / maxTotal) * 92));
      const col = document.createElement('div');
      col.className = 'u-col';
      col.innerHTML = `
        <div class="u-stack" style="height:${pctH}%">
          <div class="u-seg-cache" style="flex:${item.cache}"></div>
          <div class="u-seg-in" style="flex:${item.inp}"></div>
          <div class="u-seg-out" style="flex:${item.out}"></div>
        </div>
        <span class="u-day">${item.d}</span>
      `;
      col.addEventListener('mouseenter', () => showDay(item, idx));
      col.addEventListener('click', () => showDay(item, idx));
      barsEl.appendChild(col);
    });
    showDay(data[data.length - 2], data.length - 2);
  }

  // Plate 2: Interactive All-in-One Workspace Preview (Plain Human Copy)
  const wssBtns = [...document.querySelectorAll('#ws-showcase-tabs .wss-btn')];
  const wssStage = document.getElementById('wss-preview-stage');
  if (wssBtns.length && wssStage) {
    const WSS_DATA = {
      review: {
        head: '⌃⇧G · 逐行看改动',
        pill: '一目了然',
        title: 'AI 改了哪几行，一眼看清再放行',
        desc: '自动汇总每个文件的增删行，支持原地切换分支或新建隔离副本，绝不做「盲盒式改代码」。',
        rows: [
          ['逐文件清晰红绿对比', '改动行数实时统计', true],
          ['一键切换 / 新建 Git 分支', '随时保留安全退路', true],
          ['满意再留，不满意秒撤回', '掌控感完全在你手里', false],
        ],
      },
      tree: {
        head: '⌘P · 目录文件树',
        pill: '秒搜文件',
        title: '完整项目结构就在右手边',
        desc: '自然树状展开目录，顶部一敲关键词立刻过滤文件；想深度手改时，一键用你常用的编辑器打开。',
        rows: [
          ['自然树状展开', '层级清爽无冗余干扰', false],
          ['目录即时搜索', '输入片段秒定位文件', true],
          ['联动本机 IDE', '一键跳转外部编辑器', false],
        ],
      },
      wry: {
        head: '内置真浏览器',
        pill: '什么网页都能开',
        title: '改完前端页面，右边立刻看效果',
        desc: '不是容易被拦截的普通内嵌框，而是系统级真实浏览器内核——本地开发服、后台管理页和登录态页面都能同屏直接预览。',
        rows: [
          ['改代码与看效果同屏完成', '告别频繁 Alt+Tab 切窗', true],
          ['支持完整登录态与交互', '表单、弹窗、热重载全正常', true],
          ['绕开网页防嵌入限制', '任意文档与站点都能直开', false],
        ],
      },
      sidechat: {
        head: '侧边独立问答',
        pill: '不乱主对话',
        title: '顺手问个小问题，不打断正在跑的大活',
        desc: '主对话正在重构大功能时，右边随手拉起临时问答窗查个语法或问段报错，完全不干扰主线进度，也不浪费主对话上下文。',
        rows: [
          ['主线任务照常跑', '两边并行互不阻塞', true],
          ['不污染主对话上下文', '省 Token 且回答更准', true],
          ['用完随手关掉', '保持主线干净清爽', false],
        ],
      },
      pty: {
        head: '⌘T · 自带真终端',
        pill: '多标签可用',
        title: '右侧和底部都能开真命令行',
        desc: '支持完整交互式命令与色彩输出；Windows 下自由切换 Git Bash、WSL 或 PowerShell，macOS 直接沿用你的终端习惯。',
        rows: [
          ['底部多标签终端 (⌘T)', '一边跑服务一边跑测试', true],
          ['Windows 多 Shell 切换', 'Git Bash · WSL · PowerShell', false],
          ['macOS 原生环境继承', '常用命令开箱即用', false],
        ],
      },
    };
    const renderWss = (k) => {
      const d = WSS_DATA[k] || WSS_DATA.review;
      wssBtns.forEach((b) => b.classList.toggle('active', b.dataset.wss === k));
      wssStage.innerHTML = `
        <div>
          <div class="sp-stage-head"><span>${d.head}</span><span class="sp-stage-pill">${d.pill}</span></div>
          <h4 class="sp-stage-title">${d.title}</h4>
          <p class="sp-stage-desc">${d.desc}</p>
        </div>
        <div class="sp-stage-rows">
          ${d.rows.map(([l, r, ok]) => `<div class="sp-row"><span>${l}</span><em class="${ok ? 'sp-ok' : ''}">${r}</em></div>`).join('')}
        </div>
      `;
    };
    wssBtns.forEach((b) => b.addEventListener('click', () => renderWss(b.dataset.wss)));
    renderWss('review');
  }

  // Plate 5: Interactive Models & Extensions Hub (Plain Human Copy)
  const setBtns = [...document.querySelectorAll('#set-showcase-tabs .sets-btn')];
  const setStage = document.getElementById('sets-preview-stage');
  if (setBtns.length && setStage) {
    const SET_DATA = {
      models: {
        head: '⌘, · 模型与账号',
        pill: '不绑死厂商',
        title: '想用哪个大模型，点一下就能切换',
        desc: '支持 Claude、GPT、DeepSeek、本地模型或中转站；已有订阅账号也能直接授权登录，简单问题用快模型，难题随时切深度思考。',
        rows: [
          ['Claude / GPT / DeepSeek', '任意主流模型随心切换', true],
          ['支持已有订阅账号登录', '不用额外重复买额度', true],
          ['推理强度一滑即调', '速度与深度自由平衡', false],
        ],
      },
      skills: {
        head: '⌘, · 技能与提示词',
        pill: '复用经验',
        title: '把你的工作流存成技能，一键复用',
        desc: '常用代码审查、发版检查或固定提示词，在界面里直接新建和编辑；对话时打一个 @ 就能随时叫出来。',
        rows: [
          ['可视化管理技能库', '不用翻文件夹手改文本', true],
          ['常用提示词模板', '少打重复废话，效率翻倍', false],
          ['随时查看和编辑记忆', 'AI 记住了什么你全看得到', true],
        ],
      },
      mcp: {
        head: '⌘, · MCP 与扩展',
        pill: '点选启停',
        title: '接入外部工具和扩展，不再手改配置报错',
        desc: '连接数据库、文档、浏览器或自定义工具，全程在设置页面里点选添加和开关，还支持互动式选择卡片让 AI 遇到歧义时先问你。',
        rows: [
          ['可视化添加 MCP 工具', '连接状态一眼可见', true],
          ['互动选择卡片', '拿不准的方案直接弹窗让你选', true],
          ['一键开关桌面实操', '需要时才让 AI 控制键鼠', false],
        ],
      },
      agents: {
        head: '⌘, · 规则与外观',
        pill: '10 套主题',
        title: '立好项目规矩，换套顺眼的护眼皮肤',
        desc: '直接写下「中文回复、改完必跑测试、不要随便动老接口」等规矩，AI 每次都照办；内置 10 套经典配色与三档字号。',
        rows: [
          ['可视化编辑项目规范', '一次定好规矩，长期有效', true],
          ['10 套护眼主题 + 自定义色', '白天浅色、夜晚深色自动随心', true],
          ['上下文自动压缩', '超长对话也能一直聊下去', false],
        ],
      },
    };
    const renderSet = (k) => {
      const d = SET_DATA[k] || SET_DATA.models;
      setBtns.forEach((b) => b.classList.toggle('active', b.dataset.sets === k));
      setStage.innerHTML = `
        <div>
          <div class="sp-stage-head"><span>${d.head}</span><span class="sp-stage-pill">${d.pill}</span></div>
          <h4 class="sp-stage-title">${d.title}</h4>
          <p class="sp-stage-desc">${d.desc}</p>
        </div>
        <div class="sp-stage-rows">
          ${d.rows.map(([l, r, ok]) => `<div class="sp-row"><span>${l}</span><em class="${ok ? 'sp-ok' : ''}">${r}</em></div>`).join('')}
        </div>
      `;
    };
    setBtns.forEach((b) => b.addEventListener('click', () => renderSet(b.dataset.sets)));
    renderSet('models');
  }

  // ~/.piazza/agent File Inspector
  const fileBtns = [...document.querySelectorAll('#local-files .lf-btn')];
  const previewEl = document.getElementById('local-preview');
  if (fileBtns.length && previewEl) {
    const showFile = (k) => {
      fileBtns.forEach((b) => b.classList.toggle('active', b.dataset.lf === k));
      previewEl.textContent = LOCAL_FILES[k] || LOCAL_FILES.models;
    };
    fileBtns.forEach((b) => b.addEventListener('click', () => showFile(b.dataset.lf)));
    showFile('models');
  }

  return { selectPlate };
}

// =========================================================================
// CHAPTER 3: SPRING-ANIMATED PIAZZA VS ELECTRON PERFORMANCE CONTRAST
// =========================================================================
export function initPerfContrast(onSwitch) {
  const btns = [...document.querySelectorAll('#perf-switch .ps-btn')];
  const grid = document.getElementById('sculpt-metrics');
  const mRam = document.getElementById('m-ram');
  const mBoot = document.getElementById('m-boot');
  const mFrame = document.getElementById('m-frame');
  const mProc = document.getElementById('m-proc');
  const bRam = document.getElementById('b-ram');
  const bBoot = document.getElementById('b-boot');
  const bFrame = document.getElementById('b-frame');
  const bProc = document.getElementById('b-proc');
  if (!btns.length || !grid) return;

  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const MODES = {
    piazza: { ram: 35, boot: 0.28, frame: 1.4, proc: 0, bars: ['8%', '11%', '9%', '4%'], electron: false },
    electron: { ram: 680, boot: 2.9, frame: 16.8, proc: 7, bars: ['88%', '86%', '92%', '84%'], electron: true },
  };
  let cur = { ram: 35, boot: 0.28, frame: 1.4, proc: 0 };
  let animId = 0;

  const paintVals = (v) => {
    if (mRam) mRam.textContent = `${Math.round(v.ram)} MB`;
    if (mBoot) mBoot.textContent = `${v.boot.toFixed(2)} s`;
    if (mFrame) mFrame.textContent = `${v.frame.toFixed(1)} ms`;
    if (mProc) mProc.textContent = `${Math.round(v.proc)} 个`;
  };

  const animateTo = (target, duration = 520) => {
    const id = ++animId;
    if (reduced || duration <= 0) {
      cur = { ...target };
      paintVals(cur);
      return;
    }
    const from = { ...cur };
    let t0 = null;
    const step = (now) => {
      if (id !== animId) return;
      if (t0 === null) t0 = now;
      const p = Math.min(1, Math.max(0, now - t0) / duration);
      const e = 1 - Math.pow(1 - p, 3);
      cur = {
        ram: from.ram + (target.ram - from.ram) * e,
        boot: from.boot + (target.boot - from.boot) * e,
        frame: from.frame + (target.frame - from.frame) * e,
        proc: from.proc + (target.proc - from.proc) * e,
      };
      paintVals(cur);
      if (p < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  };

  const apply = (key, instant = false) => {
    const v = MODES[key] || MODES.piazza;
    btns.forEach((b) => b.classList.toggle('active', b.dataset.perf === key));
    grid.classList.toggle('electron', v.electron);
    if (bRam) bRam.style.width = v.bars[0];
    if (bBoot) bBoot.style.width = v.bars[1];
    if (bFrame) bFrame.style.width = v.bars[2];
    if (bProc) bProc.style.width = v.bars[3];
    animateTo(v, instant ? 0 : 540);
    onSwitch?.();
  };

  btns.forEach((b) => b.addEventListener('click', () => apply(b.dataset.perf)));

  // First-time roll-up reveal when scrolling into the Caustics stage
  let revealed = false;
  const obs = new IntersectionObserver((entries) => {
    if (!revealed && entries[0]?.isIntersecting) {
      revealed = true;
      cur = { ram: 0, boot: 0, frame: 0, proc: 0 };
      animateTo(MODES.piazza, 680);
      obs.disconnect();
    }
  }, { threshold: 0.2 });
  obs.observe(grid);
}

// =========================================================================
// HIGH-CRAFT HIDPI CUA COMPUTER-USE LIVE STUDIO CANVASES
// =========================================================================
export function initCuaCanvases() {
  const canvases = [
    { el: document.getElementById('sim-cua-canvas'), statusEl: document.getElementById('sim-cua-status'), compact: false },
    { el: document.getElementById('sim-cua-float-canvas'), statusEl: document.getElementById('sim-cua-float-status'), compact: true },
    { el: document.getElementById('specimen-cua-canvas'), statusEl: null, compact: false },
  ].filter((c) => c.el);
  if (!canvases.length) return;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // Upgrade backing buffer resolution for razor-sharp Retina rendering
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  for (const c of canvases) {
    const baseW = Number(c.el.getAttribute('width')) || 320;
    const baseH = Number(c.el.getAttribute('height')) || 200;
    c.w = baseW;
    c.h = baseH;
    c.el.width = Math.round(baseW * dpr);
    c.el.height = Math.round(baseH * dpr);
  }

  const stops = [
    { x: 0.34, y: 0.39, box: [0.23, 0.30, 0.28, 0.20], tag: 'THEME · Tokyo Night', label: '1/3 · 切换护眼主题' },
    { x: 0.74, y: 0.39, box: [0.55, 0.30, 0.33, 0.20], tag: 'TEST · cargo test', label: '2/3 · 点击校验构建' },
    { x: 0.56, y: 0.69, box: [0.23, 0.58, 0.65, 0.19], tag: 'VERIFY · 200/200 OK', label: '3/3 · 截图归档验证' },
  ];

  const drawScene = (ctx, w, h, t, compact) => {
    ctx.save();
    ctx.scale(dpr, dpr);
    ctx.clearRect(0, 0, w, h);

    // Rich midnight studio canvas with subtle radial depth
    const bg = ctx.createRadialGradient(w * 0.52, h * 0.36, 8, w * 0.5, h * 0.5, w * 0.75);
    bg.addColorStop(0, '#101d42');
    bg.addColorStop(1, '#070b18');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, w, h);

    // Delicate blueprint coordinate dot grid
    ctx.fillStyle = 'rgba(150, 185, 255, 0.10)';
    const step = compact ? 18 : 22;
    for (let x = 14; x < w; x += step) {
      for (let y = 14; y < h; y += step) {
        ctx.fillRect(x, y, 1, 1);
      }
    }

    // Controlled Desktop Window Frame with mint capture outline
    const wx = w * 0.06, wy = h * 0.08, ww = w * 0.88, wh = h * 0.84;
    ctx.save();
    ctx.shadowColor = 'rgba(94, 242, 186, 0.18)';
    ctx.shadowBlur = 18;
    ctx.fillStyle = '#0e162c';
    ctx.strokeStyle = 'rgba(94, 242, 186, 0.72)';
    ctx.lineWidth = 1.4;
    roundRect(ctx, wx, wy, ww, wh, 10);
    ctx.fill();
    ctx.stroke();
    ctx.restore();

    // Window Titlebar + URL Bar
    const barH = compact ? 19 : 24;
    ctx.fillStyle = 'rgba(255, 255, 255, 0.045)';
    roundRect(ctx, wx + 1, wy + 1, ww - 2, barH, 9);
    ctx.fill();
    ['#ff5f57', '#febc2e', '#28c840'].forEach((col, i) => {
      ctx.fillStyle = col;
      ctx.beginPath();
      ctx.arc(wx + 12 + i * (compact ? 8 : 10), wy + barH * 0.52, compact ? 2.4 : 3, 0, Math.PI * 2);
      ctx.fill();
    });

    // Translucent URL Pill
    const pillW = ww * 0.48;
    const pillX = wx + (ww - pillW) * 0.5;
    ctx.fillStyle = 'rgba(255, 255, 255, 0.06)';
    roundRect(ctx, pillX, wy + 4, pillW, barH - 8, 5);
    ctx.fill();
    ctx.fillStyle = 'rgba(215, 228, 255, 0.65)';
    ctx.font = `500 ${compact ? 7.5 : 9}px "JetBrains Mono", monospace`;
    ctx.fillText(compact ? 'localhost:4173' : 'localhost:4173 · Piazza Preview', pillX + 8, wy + barH * 0.66);

    // Miniature Left Sidebar inside Controlled Window
    const sbW = ww * 0.16;
    ctx.fillStyle = 'rgba(255, 255, 255, 0.025)';
    ctx.fillRect(wx + 1, wy + barH + 1, sbW, wh - barH - 2);
    ctx.strokeStyle = 'rgba(160, 190, 255, 0.08)';
    ctx.beginPath();
    ctx.moveTo(wx + sbW, wy + barH);
    ctx.lineTo(wx + sbW, wy + wh);
    ctx.stroke();
    for (let i = 0; i < 4; i++) {
      ctx.fillStyle = i === 1 ? 'rgba(94, 242, 186, 0.35)' : 'rgba(255, 255, 255, 0.10)';
      roundRect(ctx, wx + 7, wy + barH + 10 + i * (compact ? 11 : 16), sbW - 14, compact ? 5 : 7, 3);
      ctx.fill();
    }

    // Active Segment Interpolation
    const safeT = Math.max(0, t);
    const seg = Math.floor(safeT) % stops.length;
    const next = (seg + 1) % stops.length;
    const frac = safeT - Math.floor(safeT);
    const ease = frac < 0.68 ? (1 - Math.cos((frac / 0.68) * Math.PI)) * 0.5 : 1;
    const cx = (stops[seg].x + (stops[next].x - stops[seg].x) * ease) * w;
    const cy = (stops[seg].y + (stops[next].y - stops[seg].y) * ease) * h;

    // 3 Crisp Interactive UI Cards inside the Controlled Window
    stops.forEach((st, idx) => {
      const bx = st.box[0] * w;
      const by = st.box[1] * h;
      const bw = st.box[2] * w;
      const bh = st.box[3] * h;
      const targeted = idx === next;

      ctx.fillStyle = targeted ? 'rgba(32, 84, 240, 0.32)' : 'rgba(255, 255, 255, 0.04)';
      ctx.strokeStyle = targeted ? 'rgba(94, 242, 186, 0.85)' : 'rgba(180, 206, 255, 0.12)';
      ctx.lineWidth = targeted ? 1.4 : 1;
      roundRect(ctx, bx, by, bw, bh, 7);
      ctx.fill();
      ctx.stroke();

      // Corner targeting brackets on the locked UI element
      if (targeted) {
        const bLen = compact ? 5 : 7;
        ctx.strokeStyle = '#5ef2ba';
        ctx.lineWidth = 1.6;
        [[bx - 2, by - 2, 1, 1], [bx + bw + 2, by - 2, -1, 1], [bx - 2, by + bh + 2, 1, -1], [bx + bw + 2, by + bh + 2, -1, -1]].forEach(([px, py, sx, sy]) => {
          ctx.beginPath();
          ctx.moveTo(px + sx * bLen, py);
          ctx.lineTo(px, py);
          ctx.lineTo(px, py + sy * bLen);
          ctx.stroke();
        });
      }

      // Card label + skeleton sub-bar
      ctx.fillStyle = targeted ? '#e8fff6' : 'rgba(215, 228, 255, 0.68)';
      ctx.font = `600 ${compact ? 7.5 : 9.5}px "JetBrains Mono", monospace`;
      ctx.fillText(st.tag, bx + 8, by + (compact ? 11 : 16));

      ctx.fillStyle = targeted ? 'rgba(94, 242, 186, 0.45)' : 'rgba(255, 255, 255, 0.11)';
      roundRect(ctx, bx + 8, by + (compact ? 15 : 24), bw * 0.58, compact ? 4 : 6, 3);
      ctx.fill();
    });

    // Dual-ring mint shockwave on click phase
    if (frac >= 0.68) {
      const rFrac = (frac - 0.68) / 0.32;
      ctx.strokeStyle = `rgba(94, 242, 186, ${(1 - rFrac) * 0.9})`;
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.arc(cx, cy, 4 + rFrac * (compact ? 15 : 22), 0, Math.PI * 2);
      ctx.stroke();

      ctx.strokeStyle = `rgba(126, 184, 255, ${(1 - rFrac) * 0.55})`;
      ctx.lineWidth = 1.1;
      ctx.beginPath();
      ctx.arc(cx, cy, 8 + rFrac * (compact ? 22 : 34), 0, Math.PI * 2);
      ctx.stroke();
    }

    // Crisp Pointer Cursor + Live Coordinate Chip
    ctx.save();
    ctx.translate(cx, cy);
    ctx.shadowColor = 'rgba(0, 0, 0, 0.55)';
    ctx.shadowBlur = 6;
    ctx.fillStyle = '#5ef2ba';
    ctx.strokeStyle = '#070b18';
    ctx.lineWidth = 1.3;
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.lineTo(0, 14);
    ctx.lineTo(3.8, 10.4);
    ctx.lineTo(7.8, 15.2);
    ctx.lineTo(9.8, 13.6);
    ctx.lineTo(6.0, 8.8);
    ctx.lineTo(10.6, 8.2);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
    ctx.restore();

    if (!compact) {
      const rx = Math.round(cx * 2.4);
      const ry = Math.round(cy * 2.4);
      const chipText = `${frac >= 0.68 ? 'CLICK' : 'MOVE'} ${rx},${ry}`;
      const chipX = Math.min(w - 94, cx + 14);
      const chipY = Math.max(wy + barH + 6, cy - 10);
      ctx.fillStyle = 'rgba(7, 11, 24, 0.9)';
      ctx.strokeStyle = 'rgba(94, 242, 186, 0.5)';
      ctx.lineWidth = 1;
      roundRect(ctx, chipX, chipY, 82, 16, 4);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = '#a4fbe0';
      ctx.font = '600 8.5px "JetBrains Mono", monospace';
      ctx.fillText(chipText, chipX + 6, chipY + 11);
    }

    // Bottom Status HUD Pill
    const hudW = compact ? 112 : 196;
    const hudH = compact ? 15 : 18;
    ctx.fillStyle = 'rgba(7, 11, 24, 0.9)';
    ctx.strokeStyle = 'rgba(94, 242, 186, 0.52)';
    ctx.lineWidth = 1;
    roundRect(ctx, wx + 8, wy + wh - hudH - 6, hudW, hudH, 5);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = '#5ef2ba';
    ctx.font = `600 ${compact ? 7.5 : 9}px "JetBrains Mono", monospace`;
    ctx.fillText(compact ? '● PIAZZA CUA LIVE' : '● PIAZZA CUA · ScreenCaptureKit 60fps', wx + 14, wy + wh - 10.5);

    ctx.restore();
    return stops[next].label;
  };

  let start = null;
  const tick = (now) => {
    if (start === null) start = now;
    const t = reduced ? 1.85 : Math.max(0, now - start) * 0.00055;
    for (const c of canvases) {
      const ctx = c.el.getContext('2d');
      if (!ctx) continue;
      const label = drawScene(ctx, c.w, c.h, t, c.compact);
      if (c.statusEl) c.statusEl.textContent = label;
    }
    if (!reduced) requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
}

function roundRect(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}
