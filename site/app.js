import { initHeroAtmosphere, initCausticsShader } from './shader.js';
import { PIAZZA_THEMES, applyAppTheme } from './themes.js';
import { applyLang } from './i18n.js';
import {
  initMascot,
  initDesktopSimulator,
  initWorktreeMultiplexer,
  initGalleryShowcase,
  initPerfContrast,
  initCuaCanvases,
} from './demo.js';

const REPO = 'HoIolo/piazza';
const FALLBACK_VERSION = 'v0.4.0';

let currentLang = 'zh';
let siteTheme = 'light';
let desktopTheme = 'default';
let desktopMode = 'light';

// 1. Painterly Atmosphere Motes & WebGL2 Velvet-Sapphire Water Caustics
initHeroAtmosphere(document.getElementById('hero-atmosphere'));
initCausticsShader(document.getElementById('caustics-shader'));

// 2. Interactive Workbench, Obsidian Multiplexer, Gallery & Performance Contrast
const mascot = initMascot();
const sim = initDesktopSimulator(mascot);
const mux = initWorktreeMultiplexer();
const gallery = initGalleryShowcase();

// Fluid Morphing Glass Pill Sync Helper
function syncMorphPill(containerSel, activeSel) {
  const wrap = document.querySelector(containerSel);
  const pill = wrap?.querySelector('.morph-pill');
  const active = wrap?.querySelector(activeSel);
  if (!wrap || !pill || !active) return;
  pill.style.width = `${active.offsetWidth}px`;
  pill.style.transform = `translate3d(${active.offsetLeft}px, 0, 0)`;
  pill.style.opacity = '1';
}

const syncAllPills = () => {
  syncMorphPill('#gal-switcher', '.gal-tab.active');
  syncMorphPill('#perf-switch', '.ps-btn.active');
};

document.querySelectorAll('#gal-switcher .gal-tab').forEach((btn) => {
  btn.addEventListener('click', () => requestAnimationFrame(syncAllPills));
});

initPerfContrast(() => requestAnimationFrame(syncAllPills));
initCuaCanvases();
requestAnimationFrame(syncAllPills);
window.addEventListener('resize', syncAllPills, { passive: true });
if (document.fonts?.ready) document.fonts.ready.then(syncAllPills);

// Cinema 3D Scroll Parallax, Plinth Tilt Leveling, Liquid-Glass Sheen & Diorama Depth
const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
const progressEl = document.getElementById('scroll-progress');
const heroArtEl = document.querySelector('.hero-art');
const plinthEl = document.getElementById('glass-plinth');

const updateScrollChoreography = () => {
  const sy = window.scrollY || 0;
  const maxScroll = Math.max(1, document.documentElement.scrollHeight - window.innerHeight);
  if (progressEl) progressEl.style.setProperty('--scroll-p', (sy / maxScroll).toFixed(4));

  if (!reducedMotion) {
    if (heroArtEl) heroArtEl.style.setProperty('--hero-py', `${Math.min(180, sy * 0.22).toFixed(1)}px`);
    if (plinthEl) {
      // Subtle floating 3D showcase tilt at y=0, smoothly leveling flat to 0deg as user enters workbench
      const progress = Math.max(0, Math.min(1, sy / 420));
      const eased = 1 - Math.pow(1 - progress, 2.2);
      const tilt = (5.2 * (1 - eased)).toFixed(2);
      const scale = (0.986 + 0.014 * eased).toFixed(4);
      plinthEl.style.setProperty('--plinth-tilt', `${tilt}deg`);
      plinthEl.style.setProperty('--plinth-scale', scale);
    }
  }
};
window.addEventListener('scroll', updateScrollChoreography, { passive: true });
updateScrollChoreography();

// Cursor-Tracked Liquid-Glass Specular Sheen
document.querySelectorAll('.sheen-surface').forEach((el) => {
  el.addEventListener('pointermove', (e) => {
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height) return;
    el.style.setProperty('--mx', `${(e.clientX - r.left).toFixed(1)}px`);
    el.style.setProperty('--my', `${(e.clientY - r.top).toFixed(1)}px`);
  }, { passive: true });
});

// 3D Diorama Holographic Pin Parallax
const dioramaEl = document.getElementById('diorama-stage');
if (dioramaEl && !reducedMotion) {
  dioramaEl.addEventListener('pointermove', (e) => {
    const r = dioramaEl.getBoundingClientRect();
    const dx = ((e.clientX - r.left) / r.width - 0.5) * 2;
    const dy = ((e.clientY - r.top) / r.height - 0.5) * 2;
    dioramaEl.style.setProperty('--dx', dx.toFixed(3));
    dioramaEl.style.setProperty('--dy', dy.toFixed(3));
  }, { passive: true });
  dioramaEl.addEventListener('pointerleave', () => {
    dioramaEl.style.setProperty('--dx', '0');
    dioramaEl.style.setProperty('--dy', '0');
  });
}

// 3. 10-Theme Floating Capsule Dock
const appWindow = document.getElementById('app-window');
const themePillsEl = document.getElementById('theme-pills');
const appearToggle = document.getElementById('appearance-toggle');

function setDesktopTheme(themeId, mode = desktopMode) {
  desktopTheme = themeId;
  desktopMode = mode;
  if (appWindow) applyAppTheme(appWindow, themeId, mode);
  themePillsEl?.querySelectorAll('.theme-chip').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.themeId === themeId);
  });
  appearToggle?.querySelectorAll('button').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.appear === mode);
  });
}

function buildThemeChips() {
  if (!themePillsEl) return;
  themePillsEl.innerHTML = '';
  for (const t of PIAZZA_THEMES) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = `theme-chip${t.id === desktopTheme ? ' active' : ''}`;
    btn.dataset.themeId = t.id;
    const p = t[desktopMode];
    btn.innerHTML = `<span class="theme-swatch" style="background:linear-gradient(135deg, ${p.surface} 45%, ${p.accent} 55%)"></span><span>${currentLang === 'en' ? t.enName : t.name}</span>`;
    btn.addEventListener('click', () => setDesktopTheme(t.id, desktopMode));
    themePillsEl.appendChild(btn);
  }
}

appearToggle?.querySelectorAll('button').forEach((btn) => {
  btn.addEventListener('click', () => {
    setDesktopTheme(desktopTheme, btn.dataset.appear);
    buildThemeChips();
  });
});

// 4. Full-Site Dawn / Night Colonnade Atmosphere Toggle
const metaTheme = document.getElementById('meta-theme-color');
function setSiteTheme(next) {
  siteTheme = next === 'dark' ? 'dark' : 'light';
  document.documentElement.dataset.siteTheme = siteTheme;
  if (metaTheme) metaTheme.setAttribute('content', siteTheme === 'dark' ? '#070910' : '#faf8f4');
  setDesktopTheme(desktopTheme, siteTheme);
  buildThemeChips();
  try { localStorage.setItem('piazza-site-theme', siteTheme); } catch {}
}

document.getElementById('site-theme-toggle')?.addEventListener('click', () => {
  setSiteTheme(siteTheme === 'light' ? 'dark' : 'light');
});

let initialTheme = 'light';
try {
  const saved = localStorage.getItem('piazza-site-theme');
  if (saved === 'dark' || saved === 'light') initialTheme = saved;
} catch {}
setSiteTheme(initialTheme);

// 5. Language Switcher (ZH / EN)
const langLabel = document.getElementById('lang-label');
function toggleLanguage(nextLang) {
  currentLang = nextLang || (currentLang === 'zh' ? 'en' : 'zh');
  applyLang(currentLang);
  buildThemeChips();
  if (langLabel) langLabel.textContent = currentLang === 'zh' ? 'EN' : '中';
  updateSmartOSButtons(latestReleaseData);
  requestAnimationFrame(syncAllPills);
}
document.getElementById('lang-toggle')?.addEventListener('click', () => toggleLanguage());

// 6. Header Scroll Glass & Instant Viewport/Anchor Reveal
const siteHeader = document.getElementById('site-header');
const revealNodes = [...document.querySelectorAll('.reveal')];

const revealInViewport = () => {
  siteHeader?.classList.toggle('scrolled', (window.scrollY || 0) > 24);
  const vh = window.innerHeight || 900;
  for (const el of revealNodes) {
    if (el.classList.contains('in-view')) continue;
    const r = el.getBoundingClientRect();
    if (r.top <= vh + 100 && r.bottom >= -100) el.classList.add('in-view');
  }
};

const revealObs = new IntersectionObserver((entries) => {
  for (const e of entries) {
    if (e.isIntersecting) {
      e.target.classList.add('in-view');
      revealObs.unobserve(e.target);
    }
  }
}, { threshold: 0.01, rootMargin: '0px 0px 100px 0px' });

revealNodes.forEach((el) => revealObs.observe(el));
window.addEventListener('scroll', revealInViewport, { passive: true });
document.querySelectorAll('a[href^="#"]').forEach((link) => {
  link.addEventListener('click', () => {
    const id = link.getAttribute('href');
    if (id && id.length > 1) {
      document.querySelector(id)?.querySelectorAll('.reveal').forEach((el) => el.classList.add('in-view'));
    }
  });
});
revealInViewport();

// 7. Copy Buttons
document.querySelectorAll('.copy-btn').forEach((btn) => {
  btn.addEventListener('click', async () => {
    const text = btn.dataset.copy || '';
    try { await navigator.clipboard.writeText(text); } catch {}
    const prev = btn.textContent;
    btn.classList.add('copied');
    btn.textContent = currentLang === 'en' ? 'Copied ✓' : '已复制 ✓';
    setTimeout(() => { btn.classList.remove('copied'); btn.textContent = prev; }, 1800);
  });
});

// 8. Smart OS Detection + Live GitHub Releases Hydration
const isMac = /Mac|iPhone|iPad/i.test(navigator.platform || navigator.userAgent);
const cmdKbd = document.getElementById('cmd-kbd');
if (cmdKbd) cmdKbd.textContent = isMac ? '⌘K' : 'Ctrl K';

const APPLE_SVG = `<svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor"><path d="M18.71 19.5c-.83 1.24-1.71 2.45-3.05 2.47-1.34.03-1.77-.79-3.29-.79-1.53 0-2 .77-3.27.82-1.31.05-2.3-1.32-3.14-2.53C4.25 17 2.94 12.45 4.7 9.39c.87-1.52 2.43-2.48 4.12-2.51 1.28-.02 2.5.87 3.29.87.78 0 2.26-1.07 3.81-.91.65.03 2.47.26 3.64 1.98-.09.06-2.17 1.28-2.15 3.81.03 3.02 2.65 4.03 2.68 4.04-.03.07-.42 1.44-1.38 2.83M15.96 6.32c.68-.83 1.14-1.97 1.01-3.12-.98.04-2.17.65-2.87 1.47-.63.72-1.18 1.89-1.03 3.01 1.09.08 2.21-.55 2.89-1.36Z"/></svg>`;
const WIN_SVG = `<svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor"><path d="M3 5.55 10.35 4.5v7.1H3V5.55Zm0 12.9 7.35 1.05v-7.05H3v6Zm8.25 1.18L21 21v-8.55h-9.75v7.18Zm0-15.26v7.23H21V3l-9.75 1.37Z"/></svg>`;

let latestReleaseData = {
  tag: FALLBACK_VERSION,
  macUrl: `https://github.com/${REPO}/releases/latest`,
  winUrl: `https://github.com/${REPO}/releases/latest`,
  macSize: null,
  winSize: null,
};

function formatMB(bytes) {
  return bytes ? `${(bytes / (1024 * 1024)).toFixed(1)} MB` : null;
}

function updateSmartOSButtons(rel) {
  const pBtn = document.getElementById('hero-primary-dl');
  const pIcon = document.getElementById('hero-primary-icon');
  const pLabel = document.getElementById('hero-primary-label');
  const pVer = document.getElementById('hero-primary-ver');
  const sBtn = document.getElementById('hero-secondary-dl');
  const sLabel = document.getElementById('hero-secondary-label');
  const heroPill = document.getElementById('hero-release-pill');
  const macBtn = document.getElementById('dl-mac-btn');
  const winBtn = document.getElementById('dl-win-btn');
  const macSizeEl = document.getElementById('dl-mac-size');
  const winSizeEl = document.getElementById('dl-win-size');

  if (heroPill) heroPill.textContent = `${rel.tag} · Native Rust + CPUI · macOS Universal & Windows`;
  if (pVer) pVer.textContent = rel.tag;
  if (macBtn) macBtn.href = rel.macUrl;
  if (winBtn) winBtn.href = rel.winUrl;
  if (macSizeEl && rel.macSize) macSizeEl.textContent = `${rel.tag} · ${rel.macSize}`;
  if (winSizeEl && rel.winSize) winSizeEl.textContent = `${rel.tag} · ${rel.winSize}`;

  if (isMac) {
    if (pBtn) pBtn.href = rel.macUrl;
    if (pIcon) pIcon.innerHTML = APPLE_SVG;
    if (pLabel) pLabel.textContent = currentLang === 'en' ? 'Download for macOS' : '下载 macOS 通用版';
    if (sBtn) sBtn.href = rel.winUrl;
    if (sLabel) sLabel.textContent = currentLang === 'en' ? 'Windows x64 ZIP' : 'Windows x64 版';
  } else {
    if (pBtn) pBtn.href = rel.winUrl;
    if (pIcon) pIcon.innerHTML = WIN_SVG;
    if (pLabel) pLabel.textContent = currentLang === 'en' ? 'Download for Windows' : '下载 Windows 版';
    if (sBtn) sBtn.href = rel.macUrl;
    if (sLabel) sLabel.textContent = currentLang === 'en' ? 'macOS Universal DMG' : 'macOS 通用版';
  }
}
updateSmartOSButtons(latestReleaseData);

async function fetchGitHubMeta() {
  try {
    const [relRes, repoRes] = await Promise.all([
      fetch(`https://api.github.com/repos/${REPO}/releases/latest`),
      fetch(`https://api.github.com/repos/${REPO}`),
    ]);
    if (relRes.ok) {
      const rel = await relRes.json();
      const assets = Array.isArray(rel.assets) ? rel.assets : [];
      const mac = assets.find((a) => /\.dmg$/i.test(a.name) && /universal/i.test(a.name))
        || assets.find((a) => /\.dmg$/i.test(a.name));
      const win = assets.find((a) => /windows\.zip$/i.test(a.name))
        || assets.find((a) => /\.zip$/i.test(a.name));
      latestReleaseData = {
        tag: rel.tag_name || FALLBACK_VERSION,
        macUrl: mac?.browser_download_url || rel.html_url || latestReleaseData.macUrl,
        winUrl: win?.browser_download_url || rel.html_url || latestReleaseData.winUrl,
        macSize: formatMB(mac?.size),
        winSize: formatMB(win?.size),
      };
      updateSmartOSButtons(latestReleaseData);
    }
    if (repoRes.ok) {
      const repo = await repoRes.json();
      const starsEl = document.getElementById('gh-stars');
      if (starsEl && typeof repo.stargazers_count === 'number') {
        starsEl.textContent = `★ ${repo.stargazers_count}`;
      }
    }
  } catch {}
}
fetchGitHubMeta();

// 9. Command Palette (⌘K / Ctrl+K)
const cmdBackdrop = document.getElementById('cmd-backdrop');
const cmdInput = document.getElementById('cmd-input');
const cmdList = document.getElementById('cmd-list');
let cmdSelected = 0;

function jump(sel) {
  const target = document.querySelector(sel);
  target?.querySelectorAll('.reveal').forEach((el) => el.classList.add('in-view'));
  target?.scrollIntoView({ behavior: 'smooth', block: 'start' });
}

function getCommands() {
  const cmds = [
    { label: `切换氛围（当前：${siteTheme === 'light' ? '晨光广场' : '星夜广场'}）`, sub: 'Dawn / Night', run: () => setSiteTheme(siteTheme === 'light' ? 'dark' : 'light') },
    { label: '并行剧场：立即派发 3 条隔离 git worktree', sub: 'Multiplexer', run: () => { jump('#theater'); mux.dispatch('auth', false); } },
    { label: '交互预览：运行「重构 JWT 中间件」流式对话', sub: 'Workbench', run: () => { jump('#playground'); sim.renderScenario('refactor'); } },
    { label: '交互预览：切换至 Super Agent 任务台', sub: 'Super Agent', run: () => { jump('#playground'); sim.switchMode('agent'); } },
    { label: '全景功能：探索五合一工作区（wry 原生浏览器 / 侧聊 / PTY）', sub: 'Workspace', run: () => { jump('#gallery'); gallery.selectPlate('workspace'); requestAnimationFrame(syncAllPills); } },
    { label: '全景功能：查看长期记忆 Dream 与 14 日 Token 透视', sub: 'Telemetry', run: () => { jump('#gallery'); gallery.selectPlate('usage'); requestAnimationFrame(syncAllPills); } },
    { label: '全景功能：查看 Cua Driver 桌面操控实况', sub: 'Computer Use', run: () => { jump('#gallery'); gallery.selectPlate('cua'); requestAnimationFrame(syncAllPills); } },
    { label: '全景功能：体验可视化配置中心（模型 / MCP / Skills / AGENTS.md）', sub: 'Settings', run: () => { jump('#gallery'); gallery.selectPlate('settings'); requestAnimationFrame(syncAllPills); } },
    { label: '全景功能：浏览 ~/.piazza/agent 本地目录与 Pi CLI 互通', sub: 'Pi JSONL', run: () => { jump('#gallery'); gallery.selectPlate('local'); requestAnimationFrame(syncAllPills); } },
    { label: '三分钟上手：零外部依赖极速开工路径', sub: 'Quickstart', run: () => jump('#quickstart') },
    { label: '切换页面语言（中文 / English）', sub: currentLang.toUpperCase(), run: () => toggleLanguage() },
    { label: `下载 macOS Universal DMG (${latestReleaseData.tag})`, sub: 'Download', run: () => { window.location.href = latestReleaseData.macUrl; } },
    { label: `下载 Windows x64 ZIP (${latestReleaseData.tag})`, sub: 'Download', run: () => { window.location.href = latestReleaseData.winUrl; } },
  ];
  for (const t of PIAZZA_THEMES) {
    cmds.push({
      label: `工作台试色：${t.name}`,
      sub: `Theme · ${t.id}`,
      run: () => { jump('#playground'); setDesktopTheme(t.id, desktopMode); buildThemeChips(); },
    });
  }
  return cmds;
}

function renderCmdList(query = '') {
  if (!cmdList) return;
  const q = query.trim().toLowerCase();
  const filtered = getCommands().filter((c) => !q || c.label.toLowerCase().includes(q) || c.sub.toLowerCase().includes(q));
  cmdSelected = Math.min(cmdSelected, Math.max(0, filtered.length - 1));
  cmdList.innerHTML = '';
  filtered.forEach((c, idx) => {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = `cmd-item${idx === cmdSelected ? ' selected' : ''}`;
    btn.innerHTML = `<span>${c.label}</span><span class="cmd-item-sub">${c.sub}</span>`;
    btn.addEventListener('click', () => { closeCmd(); c.run(); });
    btn.addEventListener('mouseenter', () => {
      cmdSelected = idx;
      cmdList.querySelectorAll('.cmd-item').forEach((el, i) => el.classList.toggle('selected', i === idx));
    });
    cmdList.appendChild(btn);
  });
  cmdList._items = filtered;
}

function openCmd() {
  if (!cmdBackdrop) return;
  cmdBackdrop.hidden = false;
  cmdSelected = 0;
  if (cmdInput) { cmdInput.value = ''; cmdInput.focus(); }
  renderCmdList('');
}
function closeCmd() { if (cmdBackdrop) cmdBackdrop.hidden = true; }

document.getElementById('cmd-trigger')?.addEventListener('click', openCmd);
cmdBackdrop?.addEventListener('click', (e) => { if (e.target === cmdBackdrop) closeCmd(); });
cmdInput?.addEventListener('input', () => { cmdSelected = 0; renderCmdList(cmdInput.value); });

window.addEventListener('keydown', (e) => {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    if (cmdBackdrop?.hidden) openCmd();
    else closeCmd();
    return;
  }
  if (cmdBackdrop?.hidden) return;
  const items = cmdList?._items || [];
  if (e.key === 'Escape') { e.preventDefault(); closeCmd(); }
  else if (e.key === 'ArrowDown') { e.preventDefault(); cmdSelected = (cmdSelected + 1) % Math.max(1, items.length); renderCmdList(cmdInput?.value || ''); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); cmdSelected = (cmdSelected - 1 + Math.max(1, items.length)) % Math.max(1, items.length); renderCmdList(cmdInput?.value || ''); }
  else if (e.key === 'Enter' && items[cmdSelected]) { e.preventDefault(); const fn = items[cmdSelected].run; closeCmd(); fn(); }
});
