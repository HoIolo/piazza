// Lightweight WebGL2 architectural kinetic grid + cobalt/mint volumetric field
// Zero external dependencies; auto-pauses offscreen and respects prefers-reduced-motion.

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

float hash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
}

float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(hash(i + vec2(0.0, 0.0)), hash(i + vec2(1.0, 0.0)), u.x),
    mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
    u.y
  );
}

void main() {
  vec2 uv = v_uv;
  vec2 aspect = vec2(u_res.x / max(u_res.y, 1.0), 1.0);
  vec2 p = (uv - 0.5) * aspect;
  vec2 m = (u_mouse - 0.5) * aspect;

  // Base obsidian midnight tone
  vec3 col = vec3(0.018, 0.026, 0.055);

  // Subtle architectural perspective grid warped smoothly near cursor
  float distM = length(p - m);
  vec2 warp = p + (p - m) * exp(-distM * 3.6) * 0.14;
  float depth = 1.0 / (abs(warp.y + 0.62) + 0.34);
  vec2 gridUv = vec2(warp.x * depth * 2.1, depth * 1.15 - u_time * 0.18);
  vec2 g = abs(fract(gridUv - 0.5) - 0.5) / max(fwidth(gridUv), vec2(0.002));
  float line = 1.0 - min(min(g.x, g.y), 1.0);
  float horizonMask = smoothstep(0.68, 0.06, abs(uv.y - 0.42)) * smoothstep(0.0, 0.45, 1.0 - uv.y);

  // Traveling mint/cobalt signal pulses on grid cells
  vec2 cell = floor(gridUv);
  float pulse = smoothstep(0.92, 1.0, sin(hash(cell) * 28.0 + u_time * 1.6));
  vec3 gridCol = mix(vec3(0.16, 0.41, 0.98), vec3(0.37, 0.95, 0.73), pulse);
  col += gridCol * line * horizonMask * (0.22 + 0.35 * pulse);

  // Volumetric cobalt sapphire & mint aurora ribbons
  float n1 = noise(p * 2.2 + vec2(u_time * 0.08, -u_time * 0.05));
  float n2 = noise(p * 3.8 - vec2(u_time * 0.06, u_time * 0.09) + n1);
  float ribbon = exp(-pow((p.y - 0.12 + (n2 - 0.5) * 0.42) * 3.2, 2.0));
  col += vec3(0.11, 0.31, 0.88) * ribbon * 0.34;
  col += vec3(0.24, 0.88, 0.66) * exp(-pow((p.y + 0.04 + (n1 - 0.5) * 0.36) * 4.5, 2.0)) * 0.18;

  // Cursor radial lantern glow
  float lantern = exp(-distM * 3.4);
  col += mix(vec3(0.18, 0.42, 1.0), vec3(0.37, 0.95, 0.73), 0.55) * lantern * 0.24;

  // Fine starlight dust particles
  vec2 starUv = uv * vec2(86.0, 44.0);
  vec2 sc = floor(starUv);
  vec2 sf = fract(starUv) - 0.5;
  float rnd = hash(sc);
  if (rnd > 0.975) {
    float twinkle = 0.5 + 0.5 * sin(u_time * 2.4 + rnd * 90.0);
    float d = length(sf);
    float spark = smoothstep(0.16, 0.0, d) * twinkle * (1.0 - uv.y * 0.7);
    col += mix(vec3(0.75, 0.86, 1.0), vec3(0.37, 0.95, 0.73), step(0.988, rnd)) * spark * 0.75;
  }

  outColor = vec4(col, 1.0);
}`;

export function initHeroShader(canvas) {
  if (!canvas) return;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'low-power' });
  if (!gl) {
    initFallback2D(canvas, reduced);
    return;
  }

  const compile = (type, src) => {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      gl.deleteShader(sh);
      return null;
    }
    return sh;
  };

  const vs = compile(gl.VERTEX_SHADER, VERT);
  const fs = compile(gl.FRAGMENT_SHADER, FRAG);
  if (!vs || !fs) {
    initFallback2D(canvas, reduced);
    return;
  }

  const prog = gl.createProgram();
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    initFallback2D(canvas, reduced);
    return;
  }

  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);

  const locPos = gl.getAttribLocation(prog, 'a_pos');
  const locRes = gl.getUniformLocation(prog, 'u_res');
  const locTime = gl.getUniformLocation(prog, 'u_time');
  const locMouse = gl.getUniformLocation(prog, 'u_mouse');

  let mouse = [0.5, 0.35];
  let target = [0.5, 0.35];
  let visible = true;
  let raf = 0;

  const resize = () => {
    const dpr = Math.min(window.devicePixelRatio || 1, 1.75);
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(1, Math.floor(rect.width * dpr));
    const h = Math.max(1, Math.floor(rect.height * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
      gl.viewport(0, 0, w, h);
    }
  };

  window.addEventListener('resize', resize, { passive: true });
  window.addEventListener('pointermove', (e) => {
    const rect = canvas.getBoundingClientRect();
    if (rect.height <= 0) return;
    target[0] = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    target[1] = 1 - Math.min(1, Math.max(0, (e.clientY - rect.top) / rect.height));
  }, { passive: true });

  const obs = new IntersectionObserver((entries) => {
    visible = entries[0]?.isIntersecting ?? true;
    if (visible && !raf && !reduced) raf = requestAnimationFrame(render);
  });
  obs.observe(canvas);

  let start = null;
  const render = (now) => {
    raf = 0;
    if (start === null) start = now;
    resize();
    mouse[0] += (target[0] - mouse[0]) * 0.08;
    mouse[1] += (target[1] - mouse[1]) * 0.08;

    gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.enableVertexAttribArray(locPos);
    gl.vertexAttribPointer(locPos, 2, gl.FLOAT, false, 0, 0);
    gl.uniform2f(locRes, canvas.width, canvas.height);
    gl.uniform1f(locTime, reduced ? 2.4 : Math.max(0, now - start) * 0.001);
    gl.uniform2f(locMouse, mouse[0], mouse[1]);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);

    if (visible && !reduced) raf = requestAnimationFrame(render);
  };

  resize();
  raf = requestAnimationFrame(render);
}

function initFallback2D(canvas, reduced) {
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const draw = () => {
    const rect = canvas.getBoundingClientRect();
    canvas.width = Math.max(1, Math.floor(rect.width));
    canvas.height = Math.max(1, Math.floor(rect.height));
    const g = ctx.createRadialGradient(canvas.width * 0.5, canvas.height * 0.2, 20, canvas.width * 0.5, canvas.height * 0.2, canvas.width * 0.65);
    g.addColorStop(0, 'rgba(46,107,255,0.28)');
    g.addColorStop(0.45, 'rgba(94,242,186,0.10)');
    g.addColorStop(1, '#05070e');
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, canvas.width, canvas.height);
  };
  draw();
  if (!reduced) window.addEventListener('resize', draw, { passive: true });
}
