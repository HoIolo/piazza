// Interactive Piazza Desktop Simulator, Real Mascot Sprite Animator,
// Super Agent Architecture Inspector, Usage Hover Chart, and Cua Live Canvas.

const SCENARIOS = {
  refactor: {
    title: '重构 JWT 鉴权中间件并补齐测试',
    user: '帮我把 JWT 校验切到 EdDSA 并加上 jti 防重放检测，顺便跑完回归测试。',
    duration: '耗时 14秒',
    ctxPct: 24,
    tools: [
      { tag: 'read', text: '读取 src/auth/jwt_guard.rs 与 revocation.rs（2 个文件）' },
      { tag: 'edit', text: '更新 src/auth/jwt_guard.rs (+31 -8) 与 jwt_guard_tests.rs (+17 -4)' },
      { tag: 'bash', text: 'cargo test auth::jwt_guard — 14 passed, 0 failed (0.42s)' },
    ],
    reply: '已完成 EdDSA 强算法约束与 <code>jti</code> 重放拦截，并补充了令牌轮换后的重放回归测试。全部 14 项鉴权测试已通过，右侧「审阅」标签可直接检查逐行 Diff。',
    diff: { files: 2, add: 48, del: 12, wsTab: 'diff' },
  },
  audit: {
    title: '并行审计支付接口并发竞态',
    user: '深度扫描 checkout 支付回调链路，检查幂等锁和事务隔离是否存在竞态隐患。',
    duration: '耗时 19秒',
    ctxPct: 38,
    tools: [
      { tag: 'search', text: '定位 6 处支付状态机写入点与 outbox 投递逻辑' },
      { tag: 'read', text: '检查 orchestration/outbox.rs 与 checkout_webhook.rs' },
      { tag: 'check', text: '构造并发重入用例复现双扣风险，确认加唯一幂等键可根治' },
    ],
    reply: '发现 1 处高危竞态：<code>webhook_confirm</code> 在状态读取与更新之间缺少条件版本号（CAS）。建议改为单条 <code>UPDATE ... WHERE version = ?</code> 并复用 Outbox 幂等键，已在右侧终端输出压测复现记录。',
    diff: { files: 1, add: 26, del: 6, wsTab: 'term' },
  },
  cua: {
    title: '操控浏览器巡检响应布局',
    user: '用电脑操控打开预览窗口，依次点击主题切换与命令面板，确认无溢出和遮挡。',
    duration: '耗时 11秒',
    ctxPct: 31,
    tools: [
      { tag: 'cua', text: 'Cua Driver 锁定目标窗口 · ScreenCaptureKit 实时推流已连接' },
      { tag: 'click', text: '点击主题预设 Tokyo Night → 校验色板对比度 ≥ 7.2:1' },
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
      {
        name: 'design', dir: true, open: false, children: [
          { name: 'tokens.css', ext: '12.4 KB' },
          { name: 'themes/presetsCore.json', ext: '3.1 KB' },
        ],
      },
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

const ARCH_DETAILS = {
  prompt: {
    file: 'src-native/src/workbench/composer.rs',
    title: '开发者自然语言指令与上下文提及',
    desc: '支持 @文件 / @技能 / @历史会话 多维引用与图片粘贴；无需手动拆任务，一句复杂目标即可进入双层自治编排。',
    tags: ['@Mentions', 'Image Attachments', 'Interrupt / Queue'],
  },
  router: {
    file: 'pi-runtime/orchestration-router.mjs',
    title: 'Layer 1 · 极速 Router 智能分流',
    desc: '不挂载重型文件/终端工具，结合近期对话、跨会话活跃工单摘要与长期记忆，毫秒级决定直接回答、路由到既有工单邮箱，或并行派发多张隔离工单。',
    tags: ['Zero Heavy Tools', 'Active Ticket View', 'Memory Aware'],
  },
  worktree: {
    file: 'pi-runtime/orchestration-workspace.mjs',
    title: 'Worker A · git worktree 隔离写码',
    desc: '干净 Git 仓库优先创建轻量 git worktree --detach（脏工作区自动回退快照副本），让多张修改类工单互不踩踏、真正并行。',
    tags: ['git worktree --detach', 'Parallel Edits', 'Zero Branch Pollution'],
  },
  audit: {
    file: 'pi-runtime/orchestration-worker.mjs',
    title: 'Worker B · 只读深度代码调研',
    desc: '在独立上下文窗口中执行代码检索、依赖图追踪与安全审计，不污染主会话上下文，完成后结构化汇报给总控。',
    tags: ['Read-Only Mandate', 'Isolated Context', 'Structured Brief'],
  },
  verify: {
    file: 'pi-runtime/orchestration-verify.mjs',
    title: 'Worker C · Mandate 白名单受控校验',
    desc: '每张工单签发不可变 Mandate 契约：限定路径边界、步数/时长预算、run_check 白名单命令，且强制 can_publish = false 防止越权外发。',
    tags: ['Immutable Mandate', 'run_check Whitelist', 'can_publish=false'],
  },
  watchdog: {
    file: 'src-native/src/orchestration/watchdog.rs + super-agent.sql',
    title: '独立 Watchdog 监护与 SQLite v6 持久化',
    desc: '外部定时巡检所有运行中工单，自动捕获超预算、连续工具报错与停滞状态；所有状态与 Outbox 副作用事务落盘，重启自动恢复。',
    tags: ['SQLite v6', 'host.lock', 'Stall Detection', 'Idempotent Outbox'],
  },
  inbox: {
    file: 'src-native/src/workbench/inbox.rs',
    title: 'Attention Inbox · 注意力优先收件箱',
    desc: '只把高价值事项置顶呈现在你面前：待回答提问、看门狗告警、待审批修改与待验收补丁——支持 git apply --check --3way 预检后一键合入或建分支。',
    tags: ['git apply --3way', 'piazza/ticket-<id>', 'Zero Noise'],
  },
};

// =========================================================================
// REAL PIAZZA RED PANDA MASCOT SPRITE ANIMATOR
// =========================================================================
export function initMascot() {
  const canvas = document.getElementById('mascot-canvas');
  const btn = document.getElementById('mascot-perch');
  const bubble = document.getElementById('mascot-bubble');
  if (!canvas || !btn) return { setTyping: () => {}, celebrate: () => {} };

  const ctx = canvas.getContext('2d');
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const clips = {
    rest: { src: 'assets/pet-rest.png', count: 1, fps: 1, img: null },
    idle: { src: 'assets/pet-idle.png', count: 20, fps: 12, img: null },
    type: { src: 'assets/pet-type.png', count: 14, fps: 14, img: null },
    joy: { src: 'assets/pet-joy.png', count: 22, fps: 16, img: null },
  };

  for (const key of Object.keys(clips)) {
    const img = new Image();
    img.src = clips[key].src;
    clips[key].img = img;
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
    const fw = 192;
    const fh = 96;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(clip.img, (idx % clip.count) * fw, 0, fw, fh, 0, 0, canvas.width, canvas.height);
  };

  const loop = (now) => {
    if (reduced) {
      drawFrame('rest', 0);
      return;
    }

    if (now < joyUntil) {
      if (state !== 'joy') { state = 'joy'; frame = 0; }
    } else if (now < typingUntil) {
      if (state !== 'type') { state = 'type'; frame = 0; }
    } else if (state !== 'idle' && state !== 'rest') {
      state = 'rest';
      frame = 0;
      blinkCooldown = now + 2200 + Math.random() * 2400;
    }

    if (state === 'rest' && now > blinkCooldown) {
      state = 'idle';
      frame = 0;
    }

    const clip = clips[state];
    const interval = 1000 / clip.fps;
    if (now - lastTick >= interval) {
      lastTick = now;
      drawFrame(state, frame);
      frame += 1;
      if (state === 'idle' && frame >= clip.count) {
        state = 'rest';
        frame = 0;
        blinkCooldown = now + 2500 + Math.random() * 2800;
      } else if (frame >= clip.count) {
        frame = 0;
      }
    }
    requestAnimationFrame(loop);
  };

  requestAnimationFrame(loop);

  const cheers = ['已就绪，随时发车 🐾', 'Rust + CPUI 丝滑运行中 ⚡', '再点一下试试 ✨', 'Super Agent 待命中 🚀'];
  let cheerIdx = 0;

  const celebrate = (msg) => {
    joyUntil = performance.now() + 1500;
    if (bubble) {
      bubble.textContent = msg || cheers[cheerIdx++ % cheers.length];
      btn.classList.add('excited');
      setTimeout(() => btn.classList.remove('excited'), 1700);
    }
  };

  const setTyping = (ms = 2400) => {
    typingUntil = performance.now() + ms;
  };

  btn.addEventListener('click', () => celebrate());

  return { setTyping, celebrate };
}

// =========================================================================
// INTERACTIVE DESKTOP SIMULATOR (CHAT + SUPER AGENT + WORKSPACE)
// =========================================================================
export function initDesktopSimulator(mascot) {
  const scrollEl = document.getElementById('sim-chat-scroll');
  const titleEl = document.getElementById('sim-session-title');
  const ctxArc = document.getElementById('sim-ctx-arc');
  const ctxPctEl = document.getElementById('sim-ctx-pct');
  const inputEl = document.getElementById('sim-input');
  const sendBtn = document.getElementById('sim-send-btn');
  const appBody = document.querySelector('.app-body');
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
    document.querySelectorAll('.mode-btn').forEach((b) => {
      const on = b.dataset.simMode === mode;
      b.classList.toggle('active', on);
      b.setAttribute('aria-selected', String(on));
    });
    document.getElementById('sim-chat-view')?.classList.toggle('active', mode === 'chat');
    document.getElementById('sim-agent-view')?.classList.toggle('active', mode === 'agent');
    if (mode === 'agent') replayTickets();
  };

  const renderScenario = (key, customPrompt = null) => {
    const runId = ++activeRunId;
    const sc = SCENARIOS[key] || SCENARIOS.refactor;
    switchMode('chat');
    if (titleEl) titleEl.textContent = customPrompt ? customPrompt.slice(0, 28) : sc.title;

    document.querySelectorAll('.session-item').forEach((el) => {
      el.classList.toggle('active', el.dataset.scenario === key && !customPrompt);
    });

    if (!scrollEl) return;
    scrollEl.innerHTML = '';

    // User bubble
    const userEl = document.createElement('div');
    userEl.className = 'msg-user';
    userEl.textContent = customPrompt || sc.user;
    scrollEl.appendChild(userEl);

    // Status + collapsible process container
    const statusBtn = document.createElement('button');
    statusBtn.type = 'button';
    statusBtn.className = 'turn-status-btn shimmer';
    statusBtn.textContent = '处理中 1秒 ▾';
    scrollEl.appendChild(statusBtn);

    const processEl = document.createElement('div');
    processEl.className = 'process-panel';
    scrollEl.appendChild(processEl);

    statusBtn.addEventListener('click', () => {
      const collapsed = processEl.classList.toggle('collapsed');
      statusBtn.textContent = `${sc.duration} ${collapsed ? '▸' : '▾'}`;
    });

    mascot.setTyping(2600);
    setContextPct(Math.max(8, sc.ctxPct - 11));

    const tools = customPrompt
      ? [
          { tag: 'router', text: '检索当前项目索引与长期记忆（3 条相关上下文）' },
          { tag: 'edit', text: '生成隔离补丁并在 worktree 中执行受控验证' },
          { tag: 'check', text: 'cargo test --locked — 全部断言通过' },
        ]
      : sc.tools;

    const replyText = customPrompt
      ? `已针对「${customPrompt.replace(/[<>&]/g, '')}」完成分析与实现：代码改动已隔离校验并通过回归测试，可在右侧工作区审阅 Diff 或切入「任务编排」并行派发更多子工单。`
      : sc.reply;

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
      }, 280 + idx * 420);
    });

    setTimeout(() => {
      if (runId !== activeRunId) return;
      statusBtn.classList.remove('shimmer');
      statusBtn.textContent = `${sc.duration} ▸`;
      processEl.classList.add('collapsed');
      setContextPct(sc.ctxPct);

      const ansEl = document.createElement('div');
      ansEl.className = 'msg-assistant';
      const p = document.createElement('p');
      ansEl.appendChild(p);
      scrollEl.appendChild(ansEl);

      // Stream text smoothly in chunks
      const tokens = replyText.split(/(?=<\/?code>)|(?<=<\/code>)|(?=.{3})/g).filter(Boolean);
      let out = '';
      let ti = 0;
      const timer = setInterval(() => {
        if (runId !== activeRunId) { clearInterval(timer); return; }
        out += tokens[ti++] || '';
        p.innerHTML = out;
        scrollEl.scrollTop = scrollEl.scrollHeight;
        if (ti >= tokens.length) {
          clearInterval(timer);
          if (sc.diff.files > 0) {
            const card = document.createElement('div');
            card.className = 'diff-summary-card';
            card.innerHTML = `
              <div class="diff-summary-left">
                <span>已编辑 ${sc.diff.files} 个文件</span>
                <span class="add">+${sc.diff.add}</span>
                <span class="del">-${sc.diff.del}</span>
              </div>
              <button class="diff-open-btn" type="button">审阅变更 →</button>
            `;
            card.querySelector('.diff-open-btn')?.addEventListener('click', () => {
              appBody?.classList.remove('ws-hidden');
              selectWorkspaceTab(sc.diff.wsTab || 'diff');
            });
            ansEl.appendChild(card);
          }
          selectWorkspaceTab(sc.diff.wsTab || 'diff');
          scrollEl.scrollTop = scrollEl.scrollHeight;
        }
      }, 22);
    }, 280 + tools.length * 420 + 200);
  };

  // Mode buttons
  document.querySelectorAll('.mode-btn').forEach((b) => {
    b.addEventListener('click', () => switchMode(b.dataset.simMode));
  });

  // Sidebar sessions + composer preset chips
  document.querySelectorAll('.session-item').forEach((el) => {
    el.addEventListener('click', () => renderScenario(el.dataset.scenario));
  });
  document.querySelectorAll('.preset-chip').forEach((el) => {
    el.addEventListener('click', () => renderScenario(el.dataset.run));
  });

  // Live custom prompt submission
  const submitCustom = () => {
    const val = inputEl?.value.trim();
    if (!val) {
      renderScenario('refactor');
      return;
    }
    inputEl.value = '';
    renderScenario('refactor', val);
  };
  sendBtn?.addEventListener('click', submitCustom);
  inputEl?.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      submitCustom();
    }
  });

  // Right workspace panel toggle & tabs
  toggleRight?.addEventListener('click', () => {
    const hidden = appBody?.classList.toggle('ws-hidden');
    toggleRight.classList.toggle('active', !hidden);
  });
  document.querySelectorAll('.ws-tab').forEach((b) => {
    b.addEventListener('click', () => selectWorkspaceTab(b.dataset.ws));
  });

  // File Tree (Flat inline expansion without category headers!)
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
        const caret = n.dir ? (n.open ? '▾' : '▸') : '·';
        const icon = n.dir ? '📁' : '📄';
        row.innerHTML = `<span style="opacity:.55;width:10px">${caret}</span><span>${icon}</span><span>${n.name}</span>${n.ext ? `<span class="t-ext">${n.ext}</span>` : ''}`;
        if (n.dir) {
          row.addEventListener('click', () => {
            n.open = !n.open;
            renderTree();
          });
        } else {
          row.addEventListener('click', () => selectWorkspaceTab('diff'));
        }
        treeEl.appendChild(row);
        if (n.dir && n.open && n.children) walk(n.children, depth + 1);
      }
    };
    walk(TREE_DATA, 0);
  };
  renderTree();

  // Interactive Mini PTY Terminal
  const termOut = document.getElementById('sim-term-out');
  const TERM_REPLIES = {
    'git status -s': ['M  src-native/src/window_chrome.rs', 'M  src-native/src/computer_use/mod.rs', '✓ 工作区干净，可随时创建隔离 worktree'],
    'cargo test': ['   Running unittests src/main.rs', '   test result: ok. 200 passed; 0 failed (2.41s)'],
    'pi --version': ['@earendil-works/pi-coding-agent 1.6.0 (bundled Node v22.22.3)'],
  };
  document.querySelectorAll('.term-quick button').forEach((btn) => {
    btn.addEventListener('click', () => {
      if (!termOut) return;
      const cmd = btn.dataset.tcmd;
      const lines = TERM_REPLIES[cmd] || ['ok'];
      const head = document.createElement('div');
      head.className = 't-line';
      head.innerHTML = `<span class="t-prompt">~/piazza</span> <span class="t-cmd">$ ${cmd}</span>`;
      termOut.appendChild(head);
      for (const l of lines) {
        const d = document.createElement('div');
        d.className = `t-line ${l.includes('ok') || l.includes('✓') ? 't-ok' : 't-muted'}`;
        d.textContent = l;
        termOut.appendChild(d);
      }
      termOut.scrollTop = termOut.scrollHeight;
    });
  });

  // Super Agent Tickets Simulator
  const ticketGrid = document.getElementById('sim-ticket-grid');
  let ticketRun = 0;
  const replayTickets = () => {
    if (!ticketGrid) return;
    const id = ++ticketRun;
    const tickets = [
      { id: '#T-104', title: 'EdDSA 令牌轮换与 jti 防重放单元测试', meta: 'worktree: .worktrees/t-104 · Mandate: edit+test', pct: 32, target: 100, status: 'running' },
      { id: '#T-105', title: '全仓审计 JWT 错误码与日志脱敏边界', meta: 'read-only worker · Watchdog: 正常 (2/12 steps)', pct: 46, target: 100, status: 'running' },
      { id: '#T-106', title: '桌面端 Cua 预览流回归冒烟校验', meta: 'run_check: npm run smoke:runtime', pct: 20, target: 86, status: 'running' },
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
        if (t.pct < t.target) {
          t.pct = Math.min(t.target, t.pct + Math.floor(11 + Math.random() * 14));
          moving = true;
        }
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
    mascot.celebrate('补丁已通过 3-way 预检并合入 ✓');
    setTimeout(() => { inboxApply.textContent = '一键应用补丁'; }, 2600);
  });
  inboxBranch?.addEventListener('click', () => {
    inboxBranch.textContent = '✓ 已推送分支 piazza/ticket-104';
    setTimeout(() => { inboxBranch.textContent = '创建分支 piazza/ticket-104'; }, 2600);
  });

  // Initial default render
  renderScenario('refactor');

  return { renderScenario, switchMode, selectWorkspaceTab };
}

// =========================================================================
// SUPER AGENT ARCHITECTURE INTERACTIVE INSPECTOR
// =========================================================================
export function initArchInspector() {
  const fileEl = document.getElementById('insp-file');
  const titleEl = document.getElementById('insp-title');
  const descEl = document.getElementById('insp-desc');
  const tagsEl = document.getElementById('insp-tags');
  const nodes = document.querySelectorAll('.arch-node');

  const select = (key) => {
    const info = ARCH_DETAILS[key];
    if (!info) return;
    nodes.forEach((n) => n.classList.toggle('active', n.dataset.arch === key));
    if (fileEl) fileEl.textContent = info.file;
    if (titleEl) titleEl.textContent = info.title;
    if (descEl) descEl.textContent = info.desc;
    if (tagsEl) tagsEl.innerHTML = info.tags.map((t) => `<span>${t}</span>`).join('');
  };

  nodes.forEach((node) => {
    const key = node.dataset.arch;
    node.addEventListener('mouseenter', () => select(key));
    node.addEventListener('click', () => select(key));
    node.addEventListener('focus', () => select(key));
  });

  select('router');
}

// =========================================================================
// INTERACTIVE 14-DAY TOKEN USAGE HOVER CHART (Matches real UsagePane!)
// =========================================================================
export function initUsageChart() {
  const barsEl = document.getElementById('usage-bars');
  const tipEl = document.getElementById('usage-tooltip');
  if (!barsEl || !tipEl) return;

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

  const showTip = (item, idx) => {
    const total = item.cache + item.inp + item.out;
    const hitRate = Math.round((item.cache / (item.cache + item.inp)) * 100);
    const cost = ((item.inp * 3 + item.out * 15 + item.cache * 0.3) / 1000).toFixed(2);
    tipEl.innerHTML = `
      <div style="color:#5ef2ba;font-weight:600">12月${item.d}日 · 总计 ${(total / 1000).toFixed(2)}M tokens</div>
      <div>缓存命中 ${item.cache}k (${hitRate}%) · 输入 ${item.inp}k · 输出 ${item.out}k</div>
      <div style="color:#a0adc7">估算成本 $${cost} · 含主会话 + Super Agent</div>
    `;
    tipEl.classList.add('show');
    barsEl.querySelectorAll('.u-col').forEach((c, i) => c.classList.toggle('active', i === idx));
  };

  data.forEach((item, idx) => {
    const total = item.cache + item.inp + item.out;
    const pctH = Math.max(14, Math.round((total / maxTotal) * 92));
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
    col.addEventListener('mouseenter', () => showTip(item, idx));
    col.addEventListener('click', () => showTip(item, idx));
    barsEl.appendChild(col);
  });

  showTip(data[data.length - 2], data.length - 2);
}

// =========================================================================
// ANIMATED CUA DRIVER LIVE DESKTOP CONTROL CANVASES
// =========================================================================
export function initCuaCanvases() {
  const canvases = [
    { el: document.getElementById('sim-cua-canvas'), statusEl: document.getElementById('sim-cua-status') },
    { el: document.getElementById('bento-cua-canvas'), statusEl: null },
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
    ctx.fillStyle = '#080e1d';
    ctx.fillRect(0, 0, w, h);

    // Subtle grid
    ctx.strokeStyle = 'rgba(130, 170, 255, 0.06)';
    ctx.lineWidth = 1;
    for (let x = 24; x < w; x += 24) {
      ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, h); ctx.stroke();
    }
    for (let y = 24; y < h; y += 24) {
      ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(w, y); ctx.stroke();
    }

    // Mock controlled macOS/Windows target app window
    const wx = w * 0.08, wy = h * 0.12, ww = w * 0.84, wh = h * 0.76;
    ctx.fillStyle = '#0f172b';
    ctx.strokeStyle = 'rgba(94, 242, 186, 0.72)';
    ctx.lineWidth = 1.6;
    roundRect(ctx, wx, wy, ww, wh, 10);
    ctx.fill();
    ctx.stroke();

    // Mock titlebar inside controlled app
    ctx.fillStyle = 'rgba(255,255,255,0.05)';
    roundRect(ctx, wx + 1, wy + 1, ww - 2, 22, 9);
    ctx.fill();
    ['#ff5f57', '#febc2e', '#28c840'].forEach((c, i) => {
      ctx.fillStyle = c;
      ctx.beginPath(); ctx.arc(wx + 14 + i * 11, wy + 12, 3.2, 0, Math.PI * 2); ctx.fill();
    });

    // Target UI blocks
    const blocks = [
      { x: wx + ww * 0.08, y: wy + wh * 0.28, bw: ww * 0.34, bh: wh * 0.24 },
      { x: wx + ww * 0.54, y: wy + wh * 0.28, bw: ww * 0.36, bh: wh * 0.24 },
      { x: wx + ww * 0.32, y: wy + wh * 0.65, bw: ww * 0.42, bh: wh * 0.20 },
    ];
    blocks.forEach((b, i) => {
      ctx.fillStyle = i === 1 ? 'rgba(46, 107, 255, 0.24)' : 'rgba(255,255,255,0.045)';
      ctx.strokeStyle = i === 1 ? 'rgba(94, 242, 186, 0.45)' : 'rgba(255,255,255,0.09)';
      ctx.lineWidth = 1;
      roundRect(ctx, b.x, b.y, b.bw, b.bh, 6);
      ctx.fill();
      ctx.stroke();
    });

    // Smooth AI cursor path
    const safeT = Math.max(0, t);
    const seg = Math.floor(safeT) % stops.length;
    const next = (seg + 1) % stops.length;
    const frac = safeT - Math.floor(safeT);
    const ease = frac < 0.7 ? (1 - Math.cos((frac / 0.7) * Math.PI)) * 0.5 : 1;
    const cx = (stops[seg].x + (stops[next].x - stops[seg].x) * ease) * w;
    const cy = (stops[seg].y + (stops[next].y - stops[seg].y) * ease) * h;

    // Click ripple at arrival
    if (frac >= 0.7) {
      const rFrac = (frac - 0.7) / 0.3;
      ctx.strokeStyle = `rgba(94, 242, 186, ${1 - rFrac})`;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(cx, cy, 5 + rFrac * 20, 0, Math.PI * 2);
      ctx.stroke();
    }

    // Glowing AI cursor arrow
    ctx.save();
    ctx.translate(cx, cy);
    ctx.fillStyle = '#5ef2ba';
    ctx.shadowColor = '#5ef2ba';
    ctx.shadowBlur = 10;
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.lineTo(0, 14);
    ctx.lineTo(4, 10.5);
    ctx.lineTo(8.5, 15.5);
    ctx.lineTo(10.5, 13.8);
    ctx.lineTo(6.2, 8.8);
    ctx.lineTo(11, 8.2);
    ctx.closePath();
    ctx.fill();
    ctx.restore();

    // Floating badge inside frame
    ctx.fillStyle = 'rgba(5, 10, 22, 0.84)';
    ctx.strokeStyle = 'rgba(94, 242, 186, 0.45)';
    ctx.lineWidth = 1;
    roundRect(ctx, wx + 8, wy + wh - 24, 118, 17, 5);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = '#5ef2ba';
    ctx.font = '600 9.5px "JetBrains Mono", monospace';
    ctx.fillText('● PIAZZA CONTROL', wx + 15, wy + wh - 12);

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
