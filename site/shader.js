// 1. Interactive 60fps CPUI Frame-Time Oscilloscope (Hero Right Hardware Probe)
// Hover/move mouse across the oscilloscope to inject simulated scroll/streaming stress!
export function initCpuiScope(canvas) {
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;

  const piazzaMsEl = document.getElementById('scope-piazza-ms');
  const electronMsEl = document.getElementById('scope-electron-ms');
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  const SAMPLES = 96;
  const piazzaBuf = new Array(SAMPLES).fill(1.4);
  const electronBuf = new Array(SAMPLES).fill(15.2);

  let stress = 0;
  let targetStress = 0;
  let pointerX = -1;
  let visible = true;
  let raf = 0;
  let tickCount = 0;

  canvas.addEventListener('pointermove', (e) => {
    const r = canvas.getBoundingClientRect();
    pointerX = (e.clientX - r.left) / Math.max(1, r.width);
    targetStress = 1;
  });
  canvas.addEventListener('pointerleave', () => {
    pointerX = -1;
    targetStress = 0;
  });

  const obs = new IntersectionObserver((entries) => {
    visible = entries[0]?.isIntersecting ?? true;
    if (visible && !raf && !reduced) raf = requestAnimationFrame(render);
  });
  obs.observe(canvas);

  const render = (now) => {
    raf = 0;
    const t = now * 0.001;
    stress += (targetStress - stress) * 0.08;

    tickCount += 1;
    if (tickCount % 2 === 0 || reduced) {
      const pVal = 1.35 + Math.sin(t * 4.2) * 0.14 + stress * (0.55 + Math.sin(t * 11) * 0.18);
      const gcSpike = (Math.sin(t * 2.1) > 0.88 ? 6.5 : 0) + (stress > 0.2 ? Math.abs(Math.sin(t * 8.3)) * 12.5 * stress : 0);
      const eVal = 14.2 + Math.sin(t * 3.1) * 2.4 + gcSpike;

      piazzaBuf.push(pVal);
      piazzaBuf.shift();
      electronBuf.push(eVal);
      electronBuf.shift();

      if (tickCount % 8 === 0) {
        if (piazzaMsEl) piazzaMsEl.textContent = `${pVal.toFixed(1)} ms`;
        if (electronMsEl) electronMsEl.textContent = `${eVal.toFixed(1)} ms`;
      }
    }

    const w = canvas.width;
    const h = canvas.height;
    const padL = 36, padR = 12, padT = 16, padB = 20;
    const plotW = w - padL - padR;
    const plotH = h - padT - padB;
    const maxMs = 34;

    const yFor = (ms) => padT + plotH * (1 - Math.min(maxMs, Math.max(0, ms)) / maxMs);

    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = '#0b1224';
    ctx.fillRect(0, 0, w, h);

    // Subtle oscilloscope grid
    ctx.strokeStyle = 'rgba(160, 188, 255, 0.09)';
    ctx.lineWidth = 1;
    for (let i = 0; i <= 4; i++) {
      const y = padT + (plotH * i) / 4;
      ctx.beginPath(); ctx.moveTo(padL, y); ctx.lineTo(w - padR, y); ctx.stroke();
    }
    for (let i = 0; i <= 8; i++) {
      const x = padL + (plotW * i) / 8;
      ctx.beginPath(); ctx.moveTo(x, padT); ctx.lineTo(x, h - padB); ctx.stroke();
    }

    // 16.6ms 60fps budget threshold dashed line
    const y60 = yFor(16.6);
    ctx.save();
    ctx.strokeStyle = 'rgba(248, 113, 113, 0.48)';
    ctx.setLineDash([4, 4]);
    ctx.beginPath(); ctx.moveTo(padL, y60); ctx.lineTo(w - padR, y60); ctx.stroke();
    ctx.restore();

    // Axis labels
    ctx.fillStyle = '#6c7c9e';
    ctx.font = '500 9.5px "JetBrains Mono", monospace';
    ctx.fillText('32ms', 4, padT + 4);
    ctx.fillStyle = '#f87171';
    ctx.fillText('16.6', 4, y60 + 3);
    ctx.fillStyle = '#5ef2ba';
    ctx.fillText('0ms', 10, padT + plotH + 3);
    ctx.fillStyle = '#6c7c9e';
    ctx.fillText(stress > 0.25 ? 'STRESS LOAD ACTIVE (1000-LINE STREAM)' : 'IDLE / STREAMING · 60 FPS BUDGET', padL, h - 5);

    // Draw Electron trace (jittery slate)
    ctx.beginPath();
    electronBuf.forEach((v, i) => {
      const x = padL + (plotW * i) / (SAMPLES - 1);
      const y = yFor(v);
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    });
    ctx.strokeStyle = 'rgba(148, 163, 184, 0.72)';
    ctx.lineWidth = 1.6;
    ctx.stroke();

    // Draw Piazza Native CPUI trace (luminous mint with soft cobalt fill)
    ctx.beginPath();
    piazzaBuf.forEach((v, i) => {
      const x = padL + (plotW * i) / (SAMPLES - 1);
      const y = yFor(v);
      if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    });
    ctx.strokeStyle = '#5ef2ba';
    ctx.lineWidth = 2.2;
    ctx.shadowColor = 'rgba(94, 242, 186, 0.65)';
    ctx.shadowBlur = 8;
    ctx.stroke();
    ctx.shadowBlur = 0;

    // Area fill under Piazza trace
    ctx.lineTo(padL + plotW, padT + plotH);
    ctx.lineTo(padL, padT + plotH);
    ctx.closePath();
    const grad = ctx.createLinearGradient(0, yFor(6), 0, padT + plotH);
    grad.addColorStop(0, 'rgba(94, 242, 186, 0.24)');
    grad.addColorStop(1, 'rgba(20, 59, 214, 0.02)');
    ctx.fillStyle = grad;
    ctx.fill();

    // Interactive vertical crosshair when user hovers oscilloscope
    if (pointerX >= 0) {
      const cx = padL + pointerX * plotW;
      ctx.strokeStyle = 'rgba(94, 242, 186, 0.35)';
      ctx.lineWidth = 1;
      ctx.beginPath(); ctx.moveTo(cx, padT); ctx.lineTo(cx, padT + plotH); ctx.stroke();
    }

    if (visible && !reduced) raf = requestAnimationFrame(render);
  };

  // Pre-seed realistic waveform for crisp first frame
  for (let i = 0; i < SAMPLES; i++) {
    piazzaBuf[i] = 1.35 + Math.sin(i * 0.22) * 0.14;
    electronBuf[i] = 14.5 + Math.sin(i * 0.3) * 2.5 + (i % 23 === 0 ? 6.2 : 0);
  }
  raf = requestAnimationFrame(render);
}

// 2. Hero Circular Mascot Medallion Animator (Real 200x200 Piazza Red Panda Sprites)
export function initSealMascot() {
  const canvas = document.getElementById('seal-mascot-canvas');
  const btn = document.getElementById('hero-mascot-seal');
  if (!canvas || !btn) return;
  const ctx = canvas.getContext('2d');
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  const clips = {
    rest: { src: 'assets/rest.png', count: 1, fps: 1, img: null },
    idle: { src: 'assets/idle.png', count: 20, fps: 12, img: null },
    wave: { src: 'assets/wave.png', count: 30, fps: 16, img: null },
  };
  for (const k of Object.keys(clips)) {
    const img = new Image();
    img.src = clips[k].src;
    clips[k].img = img;
  }

  let state = 'wave';
  let frame = 0;
  let last = 0;
  let waveUntil = performance.now() + 2000;

  btn.addEventListener('click', () => {
    waveUntil = performance.now() + 2200;
    state = 'wave';
    frame = 0;
  });

  const draw = (now) => {
    if (reduced) {
      const img = clips.rest.img;
      if (img?.complete && img.naturalWidth) {
        ctx.clearRect(0, 0, 200, 200);
        ctx.drawImage(img, 0, 0, 200, 200);
      }
      return;
    }
    if (now > waveUntil && state === 'wave' && frame >= clips.wave.count - 1) {
      state = 'idle';
      frame = 0;
    }
    const c = clips[state];
    if (now - last >= 1000 / c.fps) {
      last = now;
      if (c.img?.complete && c.img.naturalWidth) {
        ctx.clearRect(0, 0, 200, 200);
        ctx.drawImage(c.img, (frame % c.count) * 200, 0, 200, 200, 0, 0, 200, 200);
      }
      frame = (frame + 1) % c.count;
    }
    requestAnimationFrame(draw);
  };
  requestAnimationFrame(draw);
}
