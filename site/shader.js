// 1. Painterly Golden-Hour Sunbeam Motes (Light) & Soft Starlight (Dark)
export function initHeroAtmosphere(canvas) {
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  const motes = Array.from({ length: 38 }, (_, i) => ({
    x: (i * 83.7 + 11) % 100,
    y: (i * 47.3 + 5) % 82,
    r: 1.2 + (i % 4) * 0.65,
    vy: -0.008 - (i % 5) * 0.003,
    vx: ((i % 7) - 3) * 0.003,
    phase: i * 1.13,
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
    for (const m of motes) {
      if (!reduced) {
        m.y = m.y + m.vy;
        if (m.y < 2) m.y = 78;
        m.x = (m.x + m.vx + 100) % 100;
      }
      const px = (m.x / 100) * w;
      const py = (m.y / 100) * h;
      const twinkle = 0.38 + 0.62 * (0.5 + 0.5 * Math.sin(t * 1.5 + m.phase));
      const grad = ctx.createRadialGradient(px, py, 0, px, py, m.r * 3.2);
      if (dark) {
        grad.addColorStop(0, `rgba(215, 232, 255, ${(0.72 * twinkle).toFixed(3)})`);
        grad.addColorStop(1, 'rgba(215, 232, 255, 0)');
      } else {
        grad.addColorStop(0, `rgba(255, 248, 228, ${(0.85 * twinkle).toFixed(3)})`);
        grad.addColorStop(1, 'rgba(255, 240, 200, 0)');
      }
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.arc(px, py, m.r * 3.2, 0, Math.PI * 2);
      ctx.fill();
    }

    if (visible && !reduced) raf = requestAnimationFrame(draw);
  };
  resize();
  raf = requestAnimationFrame(draw);
}

// 2. WebGL2 Velvet-Sapphire Water Caustics & Prism Refraction Shader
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

float causticLayer(vec2 p, float t) {
  vec2 i = p;
  float c = 0.0;
  float inten = 0.0055;
  for (int n = 0; n < 4; n++) {
    float tn = t * (1.0 - (2.4 / float(n + 1)));
    i = p + vec2(cos(tn - i.x) + sin(tn + i.y), sin(tn - i.y) + cos(tn + i.x));
    c += 1.0 / length(vec2(p.x / (sin(i.x + tn) / inten), p.y / (cos(i.y + tn) / inten)));
  }
  c /= 4.0;
  c = 1.15 - pow(c, 1.38);
  return clamp(pow(abs(c), 7.5), 0.0, 1.0);
}

void main() {
  vec2 uv = v_uv;
  vec2 aspect = vec2(u_res.x / max(u_res.y, 1.0), 1.0);
  vec2 p = (uv - 0.5) * aspect * 3.2;

  float t = u_time * 0.34;
  float c1 = causticLayer(p, t);
  float c2 = causticLayer(p * 1.18 + vec2(1.4, -0.8), t * 0.85 + 2.1);
  float caust = clamp(c1 * 0.65 + c2 * 0.5, 0.0, 1.0);

  // Base Piazza Royal Sapphire velvet gradient
  vec3 deep = vec3(0.028, 0.075, 0.28);
  vec3 mid = vec3(0.078, 0.215, 0.72);
  vec3 col = mix(deep, mid, smoothstep(0.0, 1.0, uv.y * 0.75 + 0.15));

  // Luminous prism sapphire + mint caustic highlights
  vec3 lightSapphire = vec3(0.36, 0.64, 1.0);
  vec3 mintGleam = vec3(0.37, 0.95, 0.73);
  col += lightSapphire * caust * 0.36;
  col += mintGleam * pow(caust, 2.2) * 0.32;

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

  let visible = false;
  let raf = 0;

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
    gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.enableVertexAttribArray(locPos);
    gl.vertexAttribPointer(locPos, 2, gl.FLOAT, false, 0, 0);
    gl.uniform2f(locRes, canvas.width, canvas.height);
    gl.uniform1f(locTime, reduced ? 4.2 : Math.max(0, now - start) * 0.001);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    if (visible && !reduced) raf = requestAnimationFrame(render);
  };

  resize();
  raf = requestAnimationFrame(render);
}
