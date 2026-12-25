import { initHeroShader } from './shader.js';
import { PIAZZA_THEMES, applyAppTheme } from './themes.js';
import { applyLang } from './i18n.js';
import {
  initMascot,
  initDesktopSimulator,
  initArchInspector,
  initUsageChart,
  initCuaCanvases,
} from './demo.js';

const REPO = 'HoIolo/piazza';
const FALLBACK_VERSION = 'v0.4.0';

let currentLang = 'zh';
let currentTheme = 'default';
let currentMode = 'dark';

// 1. WebGL2 Hero Shader
initHeroShader(document.getElementById('hero-shader'));

// 2. Mascot + Desktop Simulator + Interactive Widgets
const mascot = initMascot();
const sim = initDesktopSimulator(mascot);
initArchInspector();
initUsageChart();
initCuaCanvases();

// 3. 10 Real Piazza Themes Live Switcher
const appWindow = document.getElementById('app-window');
const themePillsEl = document.getElementById('theme-pills');
const appearToggle = document.getElementById('appearance-toggle');

function setDesktopTheme(themeId, mode = currentMode) {
  currentTheme = themeId;
  currentMode = mode;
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
    btn.className = `theme-chip${t.id === currentTheme ? ' active' : ''}`;
    btn.dataset.themeId = t.id;
    const p = t[currentMode];
    btn.innerHTML = `<span class="theme-swatch" style="background:linear-gradient(135deg, ${p.surface} 45%, ${p.accent} 55%)"></span><span>${currentLang === 'en' ? t.enName : t.name}</span>`;
    btn.addEventListener('click', () => setDesktopTheme(t.id, currentMode));
    themePillsEl.appendChild(btn);
  }
}

appearToggle?.querySelectorAll('button').forEach((btn) => {
  btn.addEventListener('click', () => {
    setDesktopTheme(currentTheme, btn.dataset.appear);
    buildThemeChips();
  });
});

buildThemeChips();
setDesktopTheme('default', 'dark');

// 4. Language Switcher (ZH / EN)
const langToggle = document.getElementById('lang-toggle');
function toggleLanguage(nextLang) {
  currentLang = nextLang || (currentLang === 'zh' ? 'en' : 'zh');
  applyLang(currentLang);
  buildThemeChips();
  if (langToggle) {
    langToggle.innerHTML = currentLang === 'zh'
      ? '<span class="lang-active">中</span><span class="lang-sep">/</span><span>EN</span>'
      : '<span>中</span><span class="lang-sep">/</span><span class="lang-active">EN</span>';
  }
  updateSmartOSButtons(latestReleaseData);
}
langToggle?.addEventListener('click', () => toggleLanguage());

// 5. Scroll Progress, Floating Nav & 3D-to-Flat Desktop Bezel Unfold
const progressEl = document.getElementById('scroll-progress');
const navWrap = document.getElementById('nav-wrap');
const appBezel = document.getElementById('app-bezel');
const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

const onScroll = () => {
  const scrollY = window.scrollY || 0;
  const maxScroll = Math.max(1, document.documentElement.scrollHeight - window.innerHeight);
  if (progressEl) progressEl.style.width = `${Math.min(100, (scrollY / maxScroll) * 100)}%`;
  navWrap?.classList.toggle('scrolled', scrollY > 24);

  if (appBezel && !reducedMotion) {
    const rect = appBezel.getBoundingClientRect();
    const vh = window.innerHeight || 900;
    const progress = Math.min(1, Math.max(0, (vh - rect.top) / (vh * 0.72)));
    const rotX = (1 - progress) * 8.5;
    const scale = 0.955 + progress * 0.045;
    appBezel.style.transform = `rotateX(${rotX.toFixed(2)}deg) scale(${scale.toFixed(4)})`;
  }
};
window.addEventListener('scroll', onScroll, { passive: true });
onScroll();

// 6. Scroll Reveal & Metric Counters
const markRevealed = (el) => {
  if (el.classList.contains('in-view')) return;
  el.classList.add('in-view');
  el.querySelectorAll('.counter').forEach(animateCounter);
};

const revealObs = new IntersectionObserver((entries) => {
  for (const e of entries) {
    if (!e.isIntersecting) continue;
    markRevealed(e.target);
    revealObs.unobserve(e.target);
  }
}, { threshold: 0.01, rootMargin: '0px 0px 80px 0px' });

const revealNodes = [...document.querySelectorAll('.reveal')];
revealNodes.forEach((el) => revealObs.observe(el));

const revealInViewport = () => {
  const vh = window.innerHeight || 900;
  for (const el of revealNodes) {
    if (el.classList.contains('in-view')) continue;
    const r = el.getBoundingClientRect();
    if (r.top <= vh + 80 && r.bottom >= -80) {
      markRevealed(el);
      revealObs.unobserve(el);
    }
  }
};
window.addEventListener('scroll', revealInViewport, { passive: true });
window.addEventListener('hashchange', () => setTimeout(revealInViewport, 40));
revealInViewport();

function animateCounter(el) {
  if (el.dataset.counted) return;
  el.dataset.counted = '1';
  const target = Number(el.dataset.target || 0);
  if (target === 0 || reducedMotion) {
    el.textContent = String(target);
    return;
  }
  const start = performance.now();
  const dur = 950;
  const step = (now) => {
    const p = Math.min(1, (now - start) / dur);
    const eased = 1 - Math.pow(1 - p, 3);
    el.textContent = String(Math.round(target * eased));
    if (p < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

// 7. Spotlight Cursor Border Glow on Cards
document.querySelectorAll('.spotlight').forEach((card) => {
  card.addEventListener('pointermove', (e) => {
    const r = card.getBoundingClientRect();
    card.style.setProperty('--mx', `${e.clientX - r.left}px`);
    card.style.setProperty('--my', `${e.clientY - r.top}px`);
  });
});

// 8. Copy Command Buttons
document.querySelectorAll('.copy-btn').forEach((btn) => {
  btn.addEventListener('click', async () => {
    const text = btn.dataset.copy || '';
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      const ta = document.createElement('textarea');
      ta.value = text;
      document.body.appendChild(ta);
      ta.select();
      document.execCommand('copy');
      ta.remove();
    }
    const prev = btn.textContent;
    btn.classList.add('copied');
    btn.textContent = currentLang === 'en' ? 'Copied ✓' : '已复制 ✓';
    setTimeout(() => {
      btn.classList.remove('copied');
      btn.textContent = prev;
    }, 1800);
  });
});

// 9. Smart OS Detection + Live GitHub Releases Hydration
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
  const pMeta = document.getElementById('hero-primary-meta');
  const sBtn = document.getElementById('hero-secondary-dl');
  const sLabel = document.getElementById('hero-secondary-label');
  const navVer = document.getElementById('nav-version');
  const heroBadge = document.getElementById('hero-release-badge');
  const macBtn = document.getElementById('dl-mac-btn');
  const winBtn = document.getElementById('dl-win-btn');
  const macSizeEl = document.getElementById('dl-mac-size');
  const winSizeEl = document.getElementById('dl-win-size');

  if (navVer) navVer.textContent = rel.tag;
  if (heroBadge) heroBadge.textContent = `${rel.tag} · macOS Universal & Windows Native`;
  if (pMeta) pMeta.textContent = rel.tag;

  if (macBtn) macBtn.href = rel.macUrl;
  if (winBtn) winBtn.href = rel.winUrl;
  if (macSizeEl && rel.macSize) macSizeEl.textContent = `${rel.tag} · ${rel.macSize}`;
  if (winSizeEl && rel.winSize) winSizeEl.textContent = `${rel.tag} · ${rel.winSize}`;

  if (isMac) {
    if (pBtn) pBtn.href = rel.macUrl;
    if (pIcon) pIcon.innerHTML = APPLE_SVG;
    if (pLabel) pLabel.textContent = currentLang === 'en' ? 'Download for macOS' : '下载 macOS 通用版';
    if (sBtn) sBtn.href = rel.winUrl;
    if (sLabel) sLabel.textContent = currentLang === 'en' ? 'Windows x64 ZIP' : 'Windows x64 版本';
  } else {
    if (pBtn) pBtn.href = rel.winUrl;
    if (pIcon) pIcon.innerHTML = WIN_SVG;
    if (pLabel) pLabel.textContent = currentLang === 'en' ? 'Download for Windows' : '下载 Windows x64 版';
    if (sBtn) sBtn.href = rel.macUrl;
    if (sLabel) sLabel.textContent = currentLang === 'en' ? 'macOS Universal DMG' : 'macOS Universal 版';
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
      if (starsEl && typeof repo.stargazers_count === 'number' && repo.stargazers_count > 0) {
        starsEl.textContent = `★ ${repo.stargazers_count}`;
      }
    }
  } catch {
    // Graceful fallback already populated
  }
}
fetchGitHubMeta();

// 10. Interactive Command Palette (⌘K / Ctrl+K)
const cmdBackdrop = document.getElementById('cmd-backdrop');
const cmdInput = document.getElementById('cmd-input');
const cmdList = document.getElementById('cmd-list');
const cmdTrigger = document.getElementById('cmd-trigger');
let cmdSelected = 0;

function getCommands() {
  const cmds = [
    { label: '体验：运行「重构 JWT 中间件」流式对话', sub: 'Demo · Chat', run: () => { scrollTo('#playground'); sim.renderScenario('refactor'); } },
    { label: '体验：切换至 Super Agent 多工单并行工作台', sub: 'Demo · Agent', run: () => { scrollTo('#playground'); sim.switchMode('agent'); } },
    { label: '体验：桌面操控与实时预览 (Cua Driver)', sub: 'Demo · Cua', run: () => { scrollTo('#playground'); sim.renderScenario('cua'); } },
    { label: '切换桌面主题外观（浅色 / 深色）', sub: `当前 ${currentMode}`, run: () => { setDesktopTheme(currentTheme, currentMode === 'dark' ? 'light' : 'dark'); buildThemeChips(); } },
    { label: '切换页面语言（中文 / English）', sub: currentLang.toUpperCase(), run: () => toggleLanguage() },
    { label: '跳转：双层自治编排架构图', sub: '#orchestration', run: () => scrollTo('#orchestration') },
    { label: '跳转：核心原生能力与 Token 明细', sub: '#features', run: () => scrollTo('#features') },
    { label: `下载 macOS Universal DMG (${latestReleaseData.tag})`, sub: 'Download', run: () => { window.location.href = latestReleaseData.macUrl; } },
    { label: `下载 Windows x64 ZIP (${latestReleaseData.tag})`, sub: 'Download', run: () => { window.location.href = latestReleaseData.winUrl; } },
    { label: '访问 GitHub 仓库 HoIolo/piazza', sub: 'External', run: () => window.open(`https://github.com/${REPO}`, '_blank', 'noopener') },
  ];
  for (const t of PIAZZA_THEMES) {
    cmds.push({
      label: `应用主题：${t.name}`,
      sub: `Theme · ${t.id}`,
      run: () => { scrollTo('#playground'); setDesktopTheme(t.id, currentMode); buildThemeChips(); },
    });
  }
  return cmds;
}

function scrollTo(selector) {
  document.querySelector(selector)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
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

function closeCmd() {
  if (cmdBackdrop) cmdBackdrop.hidden = true;
}

cmdTrigger?.addEventListener('click', openCmd);
cmdBackdrop?.addEventListener('click', (e) => {
  if (e.target === cmdBackdrop) closeCmd();
});
cmdInput?.addEventListener('input', () => {
  cmdSelected = 0;
  renderCmdList(cmdInput.value);
});

window.addEventListener('keydown', (e) => {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    if (cmdBackdrop?.hidden) openCmd();
    else closeCmd();
    return;
  }
  if (cmdBackdrop?.hidden) return;
  const items = cmdList?._items || [];
  if (e.key === 'Escape') {
    e.preventDefault();
    closeCmd();
  } else if (e.key === 'ArrowDown') {
    e.preventDefault();
    cmdSelected = (cmdSelected + 1) % Math.max(1, items.length);
    renderCmdList(cmdInput?.value || '');
  } else if (e.key === 'ArrowUp') {
    e.preventDefault();
    cmdSelected = (cmdSelected - 1 + Math.max(1, items.length)) % Math.max(1, items.length);
    renderCmdList(cmdInput?.value || '');
  } else if (e.key === 'Enter' && items[cmdSelected]) {
    e.preventDefault();
    const fn = items[cmdSelected].run;
    closeCmd();
    fn();
  }
});
