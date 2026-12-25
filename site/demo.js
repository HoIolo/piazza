// Piazza Interactive Workbench Simulator, Playable Git Worktree Multiplexer,
// 4-Plate Architectural Specimen Deck, Real Composer Mascot & Cua Studio Canvases.

const SCENARIOS = {
  refactor: {
    title: '重构 JWT 鉴权中间件并补齐隔离测试',
    user: '帮我把 JWT 校验切到 EdDSA 并加上 jti 防重放检测，顺便跑完回归测试。',
    duration: '耗时 14秒',
    telemetry: '218 tok/s · 首字 0.4s · 输出 1,240 token · 3 次工具调用 · Claude Sonnet',
    ctxPct: 24,
    tools: [
      { tag: 'read', text: '读取 src/auth/jwt_guard.rs 与 revocation.rs（2 个文件）' },
      { tag: 'edit', text: '更新 src/auth/jwt_guard.rs (+31 -8) 与 jwt_guard_tests.rs (+17 -4)' },
      { tag: 'bash', text: 'cargo test auth::jwt_guard — 14 passed, 0 failed (0.42s)' },
    ],
    reply: '已完成 EdDSA 强算法约束与 <code>jti</code> 重放拦截，并补充了令牌轮换后的回归测试。全部 14 项鉴权测试已通过，右侧「审阅」标签可直接检查逐行 Diff。',
    diff: { files: 2, add: 48, del: 12, wsTab: 'diff' },
  },
  audit: {
    title: '并行审计支付回调并发竞态',
    user: '深度扫描 checkout 支付回调链路，检查幂等锁和事务隔离是否存在竞态隐患。',
    duration: '耗时 19秒',
    telemetry: '194 tok/s · 首字 0.5s · 输出 1,580 token · 4 次工具调用 · DeepSeek Reasoner',
    ctxPct: 38,
    tools: [
      { tag: 'search', text: '定位 6 处支付状态机写入点与 Outbox 投递逻辑' },
      { tag: 'read', text: '检查 orchestration/outbox.rs 与 checkout_webhook.rs' },
      { tag: 'check', text: '构造并发重入用例复现双扣风险，确认加唯一幂等键可根治' },
    ],
    reply: '发现 1 处高危竞态：<code>webhook_confirm</code> 在状态读取与更新之间缺少条件版本号（CAS）。已改为单条 <code>UPDATE ... WHERE version = ?</code> 并复用 Outbox 幂等键，右侧终端已输出复现校验日志。',
    diff: { files: 1, add: 26, del: 6, wsTab: 'term' },
  },
  cua: {
    title: '操控桌面浏览器验证响应布局',
    user: '用电脑操控打开预览窗口，依次点击主题切换与命令面板，确认无溢出和遮挡。',
    duration: '耗时 11秒',
    telemetry: '242 tok/s · 首字 0.3s · 输出 890 token · Cua Driver 实操 · Claude Sonnet',
    ctxPct: 31,
    tools: [
      { tag: 'cua', text: 'Cua Driver 锁定目标窗口 · ScreenCaptureKit 实时推流已连接' },
      { tag: 'click', text: '切换主题 Tokyo Night → 校验色板对比度 ≥ 7.2:1' },
      { tag: 'verify', text: '触发 ⌘K 命令面板并截图归档（默认折叠，点击可灯箱放大）' },
    ],
    reply: '已完成 3 轮界面实操巡检：桌面浮窗实时捕获受控画面，所有浮层均严格约束在可视区内且无裁剪。右侧「桌面预览」已同步最新控制轨迹。',
    diff: { files: 0, add: 0, del: 0, wsTab: 'cua' },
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
    router: '读取 3 条长期记忆 + 全局活跃工单摘要 → 拆解为 3 条并行隔离通道',
    mergeCmd: 'git apply --check --3way .worktrees/ticket-104.patch',
    branch: 'piazza/ticket-104',
    lanes: [
      {
        id: 'LANE 01 · EDIT',
        title: 'EdDSA 令牌校验与 jti 防重放',
        wt: '.worktrees/ticket-104 (detached)',
        mandate: 'paths: src/auth/** · can_publish: false',
        steps: [
          '$ git worktree add --detach .worktrees/t-104',
          'edit src/auth/jwt_guard.rs (+31 -8)',
          'edit src/auth/jwt_guard_tests.rs (+17 -4)',
          '✓ cargo test auth::jwt_guard (14/14 ok)',
        ],
      },
      {
        id: 'LANE 02 · READ-ONLY',
        title: '全仓审计登录与刷新接口竞态',
        wt: 'isolated read-only context',
        mandate: 'mode: read-only · budget: 8 steps',
        steps: [
          'scan 19 endpoints across src/api/**',
          'trace refresh_token rotation lock order',
          'check audit log redaction on 401/403',
          '✓ 0 critical leaks · brief sent to inbox',
        ],
      },
      {
        id: 'LANE 03 · VERIFY',
        title: 'Mandate 白名单受控回归校验',
        wt: '.worktrees/verify-104',
        mandate: 'run_check: [cargo test, smoke]',
        steps: [
          '$ cargo test --locked --workspace',
          'running 200 tests ... 0 failed',
          '$ npm run smoke:runtime',
          '✓ all gates passed · 3-way patch ready',
        ],
      },
    ],
  },
  release: {
    router: '检测到发版目标 → 并行派发「资源迁移」「macOS Universal 脚本校验」「冒烟回归」',
    mergeCmd: 'git apply --check --3way .worktrees/ticket-208.patch',
    branch: 'piazza/ticket-208',
    lanes: [
      {
        id: 'LANE 01 · EDIT',
        title: '收归共享模块与资源至 src-native/',
        wt: '.worktrees/ticket-208 (detached)',
        mandate: 'paths: src-native/** · scripts/**',
        steps: [
          'move 19 backend modules + orchestration/',
          'rewrite scripts/build-mac.sh (universal)',
          'fix OcuOverlayHelper JPEG frame decode',
          '✓ cargo check --locked (0 warnings)',
        ],
      },
      {
        id: 'LANE 02 · READ-ONLY',
        title: '审计全仓失效路径与 macOS 签名边界',
        wt: 'isolated read-only context',
        mandate: 'mode: read-only · budget: 6 steps',
        steps: [
          'grep stale src-tauri / vite / e2e refs',
          'verify CFBundleIdentifier = com.piazza.app',
          'check scripts/*.sh mode 100755 & LF',
          '✓ sh -n passed on all 3 shell scripts',
        ],
      },
      {
        id: 'LANE 03 · VERIFY',
        title: '内置双运行时构建与跨平台冒烟',
        wt: '.worktrees/verify-208',
        mandate: 'run_check: [prepare, smoke, build]',
        steps: [
          '$ npm run prepare:runtime',
          '$ npm run smoke:runtime (Cua MCP OK)',
          '$ npm run build:native (0 warnings)',
          '✓ ready for v0.4.0 release tag',
        ],
      },
    ],
  },
  perf: {
    router: '识别长会话性能诊断任务 → 并行派发「时间线复用分析」「离屏像素测试」「内存基线回归」',
    mergeCmd: 'git apply --check --3way .worktrees/ticket-312.patch',
    branch: 'piazza/ticket-312',
    lanes: [
      {
        id: 'LANE 01 · EDIT',
        title: '优化千行历史消息滚动窗复用缓存',
        wt: '.worktrees/ticket-312 (detached)',
        mandate: 'paths: src-native/src/timeline*',
        steps: [
          'profile layout pass on 1,200-row chat',
          'cache measured heights in timeline_window',
          'clamp hover tooltip within viewport rect',
          '✓ frame time 4.8ms → 1.4ms (-71%)',
        ],
      },
      {
        id: 'LANE 02 · READ-ONLY',
        title: '核查空闲重绘与精灵帧内存回收',
        wt: 'isolated read-only context',
        mandate: 'mode: read-only · budget: 6 steps',
        steps: [
          'inspect welcome/sprites.rs frame cache',
          'verify idle mascot schedules 0 frames',
          'check background pool detach cleanup',
          '✓ idle CPU 0.0% · RAM steady at 35MB',
        ],
      },
      {
        id: 'LANE 03 · VERIFY',
        title: '补齐 CPUI Offscreen 离屏像素断言',
        wt: '.worktrees/verify-312',
        mandate: 'run_check: [cargo test timeline]',
        steps: [
          'add scrolling_prepends_twenty_rows test',
          'verify jump-to-bottom anchor preservation',
          '$ cargo test --locked timeline',
          '✓ 200/200 offscreen & unit tests ok',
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
  "computerUse": {
    "enabled": true,
    "visualCursor": true
  },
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
updatedAt: 2026-12-25
---

- macOS 与 Windows 统一使用 src-native 原生客户端（Rust + CPUI）作为唯一标准实现。
- 修改类编排工单对干净 Git 仓库优先使用 git worktree --detach，严禁污染主分支。
- 所有写入配置文件操作必须保留原有键顺序并先生成 .bak 原子落盘。`,
  agents: `# ~/.piazza/agent/AGENTS.md（全局指令，可在设置中可视化编辑）

## 工程规范
1. 所有浮层与面板显隐必须使用平滑过渡动效，禁止硬切。
2. 颜色、圆角与动效时长统一复用 tokens.css 设计令牌。
3. 每次代码修改后按影响范围运行：
   - cargo test --manifest-path src-native/Cargo.toml
   - npm run build:native
   - npm run smoke:runtime`,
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
// 01 // INTERACTIVE 3-PANE DESKTOP SIMULATOR
// =========================================================================
export function initDesktopSimulator(mascot) {
  const scrollEl = document.getElementById('sim-chat-scroll');
  const titleEl = document.getElementById('sim-session-title');
  const ctxArc = document.getElementById('sim-ctx-arc');
  const ctxPctEl = document.getElementById('sim-ctx-pct');
  const inputEl = document.getElementById('sim-input');
  const sendBtn = document.getElementById('sim-send-btn');
  const appBody = document.getElementById('app-body');
  const toggleRight = document.getElementById('sim-toggle-right');
  let activeRunId = 0;

  const setContextPct = (pct) => {
    const circ = 47.12;
    const clamped = Math.max(4, Math.min(96, pct));
    if (ctxArc) ctxArc.style.strokeDashoffset = String((circ * (1 - clamped / 100)).toFixed(2));
    if (ctxPctEl) ctxPctEl.textContent = `${clamped}%`;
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

  const renderScenario = (key, customPrompt = null, instant = false) => {
    const runId = ++activeRunId;
    const sc = SCENARIOS[key] || SCENARIOS.refactor;
    switchMode('chat');
    if (titleEl) titleEl.textContent = customPrompt ? customPrompt.slice(0, 28) : sc.title;
    document.querySelectorAll('.sb-thread').forEach((el) => {
      el.classList.toggle('active', el.dataset.scenario === key && !customPrompt);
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
    statusBtn.textContent = instant ? `${sc.duration} ▸` : '处理中 1秒 ▾';
    scrollEl.appendChild(statusBtn);

    const processEl = document.createElement('div');
    processEl.className = instant ? 'process-panel collapsed' : 'process-panel';
    scrollEl.appendChild(processEl);

    statusBtn.addEventListener('click', () => {
      const collapsed = processEl.classList.toggle('collapsed');
      statusBtn.textContent = `${sc.duration} ${collapsed ? '▸' : '▾'}`;
    });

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
      const tel = document.createElement('div');
      tel.className = 'msg-telemetry';
      tel.textContent = sc.telemetry;
      ansEl.appendChild(tel);

      if (sc.diff.files > 0) {
        const card = document.createElement('div');
        card.className = 'diff-summary-card';
        card.innerHTML = `
          <div>已编辑 <strong>${sc.diff.files}</strong> 个文件 <em class="diff-plus">+${sc.diff.add}</em> <em class="diff-minus">-${sc.diff.del}</em></div>
          <button class="diff-open-btn" type="button">审阅变更 →</button>
        `;
        card.querySelector('.diff-open-btn')?.addEventListener('click', () => {
          appBody?.classList.remove('ws-hidden');
          selectWorkspaceTab(sc.diff.wsTab || 'diff');
        });
        ansEl.appendChild(card);
      }
      scrollEl.appendChild(ansEl);
      selectWorkspaceTab(sc.diff.wsTab || 'diff');
      setContextPct(sc.ctxPct);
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
        statusBtn.textContent = `处理中 ${(idx + 1) * 4}秒 ▾`;
        setContextPct(sc.ctxPct - (tools.length - idx - 1) * 4);
        scrollEl.scrollTop = scrollEl.scrollHeight;
      }, 240 + idx * 380);
    });

    setTimeout(() => {
      if (runId !== activeRunId) return;
      statusBtn.textContent = `${sc.duration} ▸`;
      processEl.classList.add('collapsed');
      appendAnswer();
    }, 240 + tools.length * 380 + 200);
  };

  document.querySelectorAll('.mode-seg-btn').forEach((b) => b.addEventListener('click', () => switchMode(b.dataset.simMode)));
  document.querySelectorAll('.sb-thread').forEach((el) => el.addEventListener('click', () => renderScenario(el.dataset.scenario)));
  document.querySelectorAll('.sim-chip').forEach((el) => el.addEventListener('click', () => renderScenario(el.dataset.run)));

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
  const renderTree = () => {
    if (!treeEl) return;
    treeEl.innerHTML = '';
    const walk = (nodes, depth) => {
      for (const n of nodes) {
        const row = document.createElement('button');
        row.type = 'button';
        row.className = 'tree-row';
        row.style.paddingLeft = `${8 + depth * 14}px`;
        row.innerHTML = `<span style="opacity:.5;width:10px">${n.dir ? (n.open ? '▾' : '▸') : '·'}</span><span>${n.dir ? '📁' : '📄'}</span><span>${n.name}</span>${n.ext ? `<span class="t-ext">${n.ext}</span>` : ''}`;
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
      { id: '#T-104', title: 'EdDSA 令牌轮换与 jti 防重放单元测试', meta: 'worktree: .worktrees/t-104 · Mandate: edit+test', pct: 35, target: 100 },
      { id: '#T-105', title: '全仓审计 JWT 错误码与日志脱敏边界', meta: 'read-only worker · Watchdog: 正常 (2/12 steps)', pct: 48, target: 100 },
      { id: '#T-106', title: '桌面端 Cua 预览流回归冒烟校验', meta: 'run_check: npm run smoke:runtime', pct: 24, target: 88 },
    ];
    const draw = () => {
      ticketGrid.innerHTML = tickets.map((t) => `
        <div class="ticket-card">
          <div class="ticket-head">
            <div><span class="ticket-id">${t.id}</span><strong>${t.title}</strong></div>
            <span class="ticket-state ${t.pct >= 100 ? 'done' : 'running'}">${t.pct >= 100 ? '待验收 ✓' : `执行中 ${t.pct}%`}</span>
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
    inboxApply.textContent = '✓ 补丁已安全合入工作区';
    mascot.celebrate();
    setTimeout(() => { inboxApply.textContent = '一键应用补丁'; }, 2400);
  });
  inboxBranch?.addEventListener('click', () => {
    inboxBranch.textContent = '✓ 已创建分支 piazza/ticket-104';
    setTimeout(() => { inboxBranch.textContent = '新建分支 piazza/ticket-104'; }, 2400);
  });

  renderScenario('refactor', null, true);
  return { renderScenario, switchMode, selectWorkspaceTab };
}

// =========================================================================
// 02 // PLAYABLE GIT WORKTREE MULTIPLEXER CONSOLE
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
    if (wdState) wdState.textContent = instant ? '全部通道已通过 · SQLite v6' : '实时巡检 3 条并行通道…';
    if (mergeTag) mergeTag.textContent = instant ? '3-WAY PRECHECK PASSED ✓' : 'RUNNING WORKTREES…';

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
              <span class="lane-status ${done ? 'done' : ''}">${done ? 'VERIFIED ✓' : `STEP ${l.shown}/${l.steps.length}`}</span>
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
        if (wdState) wdState.textContent = '全部通道已通过 · SQLite v6';
        if (mergeTag) mergeTag.textContent = '3-WAY PRECHECK PASSED ✓';
      }
    }, 520);
  };

  document.querySelectorAll('#mux-missions .mux-m-btn').forEach((b) => {
    b.addEventListener('click', () => dispatch(b.dataset.mission, false));
  });
  document.getElementById('mux-dispatch-btn')?.addEventListener('click', () => dispatch(currentMission, false));

  applyBtn?.addEventListener('click', () => {
    applyBtn.textContent = '✓ 已通过 3-way 预检并应用';
    setTimeout(() => { applyBtn.textContent = '一键应用到工作区'; }, 2400);
  });
  branchBtn?.addEventListener('click', () => {
    const br = (MUX_MISSIONS[currentMission] || MUX_MISSIONS.auth).branch;
    branchBtn.textContent = `✓ 已创建分支 ${br}`;
    setTimeout(() => { branchBtn.textContent = '创建独立分支'; }, 2400);
  });

  dispatch('auth', true);
  return { dispatch };
}

// =========================================================================
// 03 // 4-PLATE ARCHITECTURAL SPECIMEN DECK
// =========================================================================
export function initSpecimenDeck() {
  const btns = [...document.querySelectorAll('#plate-list .plate-btn')];
  const panels = [...document.querySelectorAll('[data-spec-panel]')];

  const selectPlate = (key) => {
    btns.forEach((b) => {
      const on = b.dataset.plate === key;
      b.classList.toggle('active', on);
      b.setAttribute('aria-selected', String(on));
    });
    panels.forEach((p) => p.classList.toggle('active', p.dataset.specPanel === key));
  };
  btns.forEach((b) => b.addEventListener('click', () => selectPlate(b.dataset.plate)));
  selectPlate('usage');

  // Plate 01: 14-day Token Usage Chart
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
        <strong style="color:var(--cobalt)">12/${item.d} · ${(total / 1000).toFixed(2)}M tokens</strong>
        · 缓存 <strong>${item.cache}k (${hitRate}%)</strong> · 输入 ${item.inp}k · 输出 ${item.out}k · $${cost}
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

  // Plate 04: ~/.piazza/agent Interactive File Inspector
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
// ANIMATED CUA DRIVER CANVASES (WORKBENCH + SPECIMEN 02)
// =========================================================================
export function initCuaCanvases() {
  const canvases = [
    { el: document.getElementById('sim-cua-canvas'), statusEl: document.getElementById('sim-cua-status') },
    { el: document.getElementById('specimen-cua-canvas'), statusEl: null },
  ].filter((c) => c.el);
  if (!canvases.length) return;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  const stops = [
    { x: 0.25, y: 0.36, label: '1/3 · 定位菜单按钮' },
    { x: 0.72, y: 0.42, label: '2/3 · 点击校验构建' },
    { x: 0.56, y: 0.74, label: '3/3 · 截图归档验证' },
  ];

  const drawScene = (ctx, w, h, t) => {
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = '#090f1f';
    ctx.fillRect(0, 0, w, h);

    ctx.strokeStyle = 'rgba(160, 190, 255, 0.06)';
    ctx.lineWidth = 1;
    for (let x = 24; x < w; x += 24) { ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, h); ctx.stroke(); }
    for (let y = 24; y < h; y += 24) { ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(w, y); ctx.stroke(); }

    const wx = w * 0.08, wy = h * 0.11, ww = w * 0.84, wh = h * 0.78;
    ctx.fillStyle = '#111a33';
    ctx.strokeStyle = '#5ef2ba';
    ctx.lineWidth = 1.6;
    roundRect(ctx, wx, wy, ww, wh, 9);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = 'rgba(255,255,255,0.06)';
    roundRect(ctx, wx + 1, wy + 1, ww - 2, 20, 8);
    ctx.fill();
    ['#ff5f57', '#febc2e', '#28c840'].forEach((c, i) => {
      ctx.fillStyle = c;
      ctx.beginPath(); ctx.arc(wx + 13 + i * 10, wy + 11, 3, 0, Math.PI * 2); ctx.fill();
    });

    const blocks = [
      { x: wx + ww * 0.08, y: wy + wh * 0.28, bw: ww * 0.34, bh: wh * 0.24 },
      { x: wx + ww * 0.54, y: wy + wh * 0.28, bw: ww * 0.36, bh: wh * 0.24 },
      { x: wx + ww * 0.30, y: wy + wh * 0.65, bw: ww * 0.44, bh: wh * 0.20 },
    ];
    blocks.forEach((b, i) => {
      ctx.fillStyle = i === 1 ? 'rgba(20, 59, 214, 0.42)' : 'rgba(255,255,255,0.045)';
      ctx.strokeStyle = i === 1 ? 'rgba(94, 242, 186, 0.55)' : 'rgba(255,255,255,0.1)';
      ctx.lineWidth = 1;
      roundRect(ctx, b.x, b.y, b.bw, b.bh, 6);
      ctx.fill();
      ctx.stroke();
    });

    const safeT = Math.max(0, t);
    const seg = Math.floor(safeT) % stops.length;
    const next = (seg + 1) % stops.length;
    const frac = safeT - Math.floor(safeT);
    const ease = frac < 0.7 ? (1 - Math.cos((frac / 0.7) * Math.PI)) * 0.5 : 1;
    const cx = (stops[seg].x + (stops[next].x - stops[seg].x) * ease) * w;
    const cy = (stops[seg].y + (stops[next].y - stops[seg].y) * ease) * h;

    if (frac >= 0.7) {
      const rFrac = (frac - 0.7) / 0.3;
      ctx.strokeStyle = `rgba(94, 242, 186, ${1 - rFrac})`;
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.arc(cx, cy, 4 + rFrac * 18, 0, Math.PI * 2);
      ctx.stroke();
    }

    ctx.save();
    ctx.translate(cx, cy);
    ctx.fillStyle = '#5ef2ba';
    ctx.strokeStyle = '#090f1f';
    ctx.lineWidth = 1.2;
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

    ctx.fillStyle = 'rgba(9, 15, 31, 0.88)';
    ctx.strokeStyle = 'rgba(94, 242, 186, 0.55)';
    ctx.lineWidth = 1;
    roundRect(ctx, wx + 8, wy + wh - 23, 118, 17, 5);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = '#5ef2ba';
    ctx.font = '600 9px "JetBrains Mono", monospace';
    ctx.fillText('● PIAZZA CUA LIVE', wx + 15, wy + wh - 11.5);

    return stops[next].label;
  };

  let start = null;
  const tick = (now) => {
    if (start === null) start = now;
    const t = reduced ? 1.85 : Math.max(0, now - start) * 0.00055;
    for (const c of canvases) {
      const ctx = c.el.getContext('2d');
      if (!ctx) continue;
      const label = drawScene(ctx, c.el.width, c.el.height, t);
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
