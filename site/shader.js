// 1. Painterly Golden-Hour Sunbeam Shafts & Motes (Dawn) / Starlight Glimmer (Night)
export function initHeroAtmosphere(canvas) {
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  const motes = Array.from({ length: 44 }, (_, i) => ({
    x: (i * 83.7 + 11) % 100,
    y: (i * 47.3 + 5) % 80,
    r: 1.1 + (i % 4) * 0.68,
    vy: -0.007 - (i % 5) * 0.0028,
    vx: ((i % 7) - 3) * 0.0028,
    phase: i * 1.17,
  }));

  let visible = true;
  let raf = 0;

  const resize = () => {
    const r = canvas.getBoundingClientRect();
    const w = Math.max(1, Math.floor(r.width));
    const h = Math.max(1, Math.floor(r.height));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
  };

  const obs = new IntersectionObserver((entries) => {
    visible = entries[0]?.isIntersecting ?? true;
    if (visible && !raf && !reduced) raf = requestAnimationFrame(draw);
  });
  obs.observe(canvas);
  window.addEventListener('resize', resize, { passive: true });

  let start = null;
  const draw = (now) => {
    raf = 0;
    if (start === null) start = now;
    resize();
    const w = canvas.width;
    const h = canvas.height;
    const dark = document.documentElement.dataset.siteTheme === 'dark';
    const t = Math.max(0, now - start) * 0.001;

    ctx.clearRect(0, 0, w, h);

    // Subtle atmospheric diagonal light shafts in Dawn / ethereal zenith aura in Night
    ctx.save();
    if (!dark) {
      for (let s = 0; s < 3; s++) {
        const bx = w * (0.24 + s * 0.26) + Math.sin(t * 0.28 + s * 1.7) * 32;
        const grad = ctx.createLinearGradient(bx - 120, 0, bx + 160, h * 0.65);
        grad.addColorStop(0, 'rgba(255, 249, 232, 0.14)');
        grad.addColorStop(0.55, 'rgba(255, 245, 220, 0.045)');
        grad.addColorStop(1, 'rgba(255, 245, 220, 0)');
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.moveTo(bx - 140, 0);
        ctx.lineTo(bx + 70, 0);
        ctx.lineTo(bx + 240, h * 0.72);
        ctx.lineTo(bx - 20, h * 0.72);
        ctx.closePath();
        ctx.fill();
      }
    } else {
      const aura = ctx.createRadialGradient(w * 0.5, h * 0.12, 0, w * 0.5, h * 0.12, w * 0.52);
      aura.addColorStop(0, 'rgba(78, 134, 255, 0.14)');
      aura.addColorStop(0.5, 'rgba(94, 242, 186, 0.04)');
      aura.addColorStop(1, 'rgba(7, 9, 16, 0)');
      ctx.fillStyle = aura;
      ctx.fillRect(0, 0, w, h * 0.72);
    }
    ctx.restore();

    // Floating dust motes / pinpoint starlight
    for (const m of motes) {
      if (!reduced) {
        m.y += m.vy;
        if (m.y < 2) m.y = 76;
        m.x = (m.x + m.vx + 100) % 100;
      }
      const px = (m.x / 100) * w;
      const py = (m.y / 100) * h;
      const twinkle = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(t * 1.45 + m.phase));
      const radius = m.r * (dark ? 2.6 : 3.4);
      const grad = ctx.createRadialGradient(px, py, 0, px, py, radius);
      if (dark) {
        grad.addColorStop(0, `rgba(224, 238, 255, ${(0.82 * twinkle).toFixed(3)})`);
        grad.addColorStop(0.45, `rgba(126, 178, 255, ${(0.24 * twinkle).toFixed(3)})`);
        grad.addColorStop(1, 'rgba(126, 178, 255, 0)');
      } else {
        grad.addColorStop(0, `rgba(255, 251, 236, ${(0.88 * twinkle).toFixed(3)})`);
        grad.addColorStop(1, 'rgba(255, 242, 206, 0)');
      }
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.arc(px, py, radius, 0, Math.PI * 2);
      ctx.fill();
    }

    if (visible && !reduced) raf = requestAnimationFrame(draw);
  };
  resize();
  raf = requestAnimationFrame(draw);
}

// 2. WebGL2 Crystalline Voronoi Water Caustics with Chromatic Prism Dispersion & Cursor Glow
const VERT = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
  v_uv = a_pos * 0.5 + 0.5;
  gl_Position = vec4(a_pos, 0.0, 1.0);
}`;

const FRAG = `#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 outColor;

uniform vec2 u_res;
uniform float u_time;
uniform vec2 u_mouse;

vec2 hash22(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.xx + p3.yz) * p3.zy);
}

// Crisp cellular Voronoi edge-ridge caustic web (F2 - F1)
float voronoiCaustic(vec2 x, float t) {
  vec2 n = floor(x);
  vec2 f = fract(x);
  float f1 = 8.0;
  float f2 = 8.0;
  for (int j = -1; j <= 1; j++) {
    for (int i = -1; i <= 1; i++) {
      vec2 g = vec2(float(i), float(j));
      vec2 o = hash22(n + g);
      o = 0.5 + 0.44 * sin(t * 0.92 + 6.2831 * o);
      vec2 r = g + o - f;
      float d = dot(r, r);
      if (d < f1) {
        f2 = f1;
        f1 = d;
      } else if (d < f2) {
        f2 = d;
      }
    }
  }
  float edge = sqrt(f2) - sqrt(f1);
  // Razor-sharp luminous filament along Voronoi ridges + soft caustic bloom
  float filament = exp(-edge * 13.5);
  float glow = exp(-edge * 3.8) * 0.24;
  return filament + glow;
}

float causticField(vec2 p, float t) {
  vec2 drift = vec2(t * 0.09, -t * 0.06);
  // Subtle liquid wave distortion
  vec2 warp = vec2(
    sin(p.y * 1.4 + t * 0.65) * 0.18,
    cos(p.x * 1.3 - t * 0.58) * 0.18
  );
  float layer1 = voronoiCaustic(p * 3.1 + drift + warp, t);
  float layer2 = voronoiCaustic(p * 5.2 - drift * 1.15 - warp * 0.7 + vec2(4.1, 2.3), t * 1.18 + 1.9);
  return clamp(layer1 * 0.68 + layer2 * 0.46, 0.0, 1.45);
}

void main() {
  vec2 uv = v_uv;
  vec2 aspect = vec2(u_res.x / max(u_res.y, 1.0), 1.0);
  vec2 p = (uv - 0.5) * aspect;
  vec2 mp = (u_mouse - 0.5) * aspect;

  float t = u_time * 0.62;

  // Chromatic prism dispersion: slight radial RGB offset along caustic webs
  vec2 disp = (uv - 0.5) * 0.018;
  float cR = causticField(p + disp, t);
  float cG = causticField(p, t);
  float cB = causticField(p - disp, t);

  // Interactive soft prism focal boost around pointer
  float cursorGlow = exp(-dot(p - mp, p - mp) * 3.2);

  // Deep velvety royal sapphire base with subtle architectural depth gradient
  vec3 abyss = vec3(0.016, 0.044, 0.18);
  vec3 royal = vec3(0.046, 0.145, 0.52);
  vec3 horizon = vec3(0.088, 0.275, 0.78);
  float yMix = smoothstep(0.0, 1.0, uv.y);
  vec3 col = mix(abyss, royal, smoothstep(0.0, 0.68, yMix));
  col = mix(col, horizon, pow(1.0 - abs(uv.x - 0.5) * 1.5, 2.0) * 0.34);

  // Add crystalline chromatic filaments (cobalt -> aqua ice -> sparkling mint)
  vec3 causticCol = vec3(
    cR * 0.30 + pow(cR, 2.4) * 0.36,
    cG * 0.62 + pow(cG, 2.2) * 0.44,
    cB * 0.96 + pow(cB, 2.0) * 0.32
  );

  float intensity = 0.42 + cursorGlow * 0.24;
  col += causticCol * intensity;
  // Mint prism sparkle on peak intersections (clamped so text stays readable)
  float peak = smoothstep(0.82, 1.38, cG);
  col += vec3(0.35, 0.92, 0.72) * peak * (0.32 + cursorGlow * 0.18);
  col = min(col, vec3(0.86, 0.94, 1.0));

  // Gentle top/bottom velvet vignette so typography always pops cleanly
  float vig = smoothstep(1.35, 0.25, length((uv - vec2(0.5, 0.48)) * vec2(1.15, 1.35)));
  col *= (0.64 + 0.36 * vig);

  outColor = vec4(col, 1.0);
}`;

export function initCausticsShader(canvas) {
  if (!canvas) return;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'low-power' });
  if (!gl) {
    canvas.style.background = 'radial-gradient(circle at 50% 25%, #1945de, #071654 75%)';
    return;
  }

  const compile = (type, src) => {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) { gl.deleteShader(s); return null; }
    return s;
  };
  const vs = compile(gl.VERTEX_SHADER, VERT);
  const fs = compile(gl.FRAGMENT_SHADER, FRAG);
  if (!vs || !fs) return;

  const prog = gl.createProgram();
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return;

  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);

  const locPos = gl.getAttribLocation(prog, 'a_pos');
  const locRes = gl.getUniformLocation(prog, 'u_res');
  const locTime = gl.getUniformLocation(prog, 'u_time');
  const locMouse = gl.getUniformLocation(prog, 'u_mouse');

  let visible = false;
  let raf = 0;
  let targetX = 0.5, targetY = 0.55;
  let curX = 0.5, curY = 0.55;

  const section = canvas.closest('section') || canvas;
  section.addEventListener('pointermove', (e) => {
    const r = canvas.getBoundingClientRect();
    if (!r.width || !r.height) return;
    targetX = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
    targetY = Math.max(0, Math.min(1, 1 - (e.clientY - r.top) / r.height));
  }, { passive: true });

  const resize = () => {
    const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    const r = canvas.getBoundingClientRect();
    const w = Math.max(1, Math.floor(r.width * dpr));
    const h = Math.max(1, Math.floor(r.height * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
      gl.viewport(0, 0, w, h);
    }
  };

  const obs = new IntersectionObserver((entries) => {
    visible = entries[0]?.isIntersecting ?? false;
    if (visible && !raf) raf = requestAnimationFrame(render);
  }, { rootMargin: '150px 0px' });
  obs.observe(canvas);
  window.addEventListener('resize', resize, { passive: true });

  let start = null;
  const render = (now) => {
    raf = 0;
    if (start === null) start = now;
    resize();
    curX += (targetX - curX) * 0.06;
    curY += (targetY - curY) * 0.06;

    gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.enableVertexAttribArray(locPos);
    gl.vertexAttribPointer(locPos, 2, gl.FLOAT, false, 0, 0);
    gl.uniform2f(locRes, canvas.width, canvas.height);
    gl.uniform1f(locTime, reduced ? 4.2 : Math.max(0, now - start) * 0.001);
    gl.uniform2f(locMouse, curX, curY);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    if (visible && !reduced) raf = requestAnimationFrame(render);
  };

  resize();
  raf = requestAnimationFrame(render);
}
