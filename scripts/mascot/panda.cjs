const face = require('./face.cjs')
const { body, paw } = require('./body.cjs')

const colors = {
  fur: ['#ffae4c', '#f77732', '#cd4030'],
  cream: ['#fffefa', '#fff2d9', '#ffdeb5'],
  inner: ['#7f3733', '#b5493d'],
  eye: ['#291a27', '#331e2c', '#764033'],
  choco: ['#854739', '#582e31', '#3d2531'],
  coat: ['#eb6233', '#bb4131', '#7b3330'],
  belly: ['#ffb45c', '#f8863e'],
  scarf: ['#60ebce', '#13c2ac', '#068980'],
}
const gradients = Object.entries(colors)
  .map(
    ([name, stops]) =>
      `<linearGradient id="${name}" x1=".3" y1="0" x2=".45" y2="1">${stops
        .map((c, i) => `<stop offset="${i / (stops.length - 1)}" stop-color="${c}"/>`)
        .join('')}</linearGradient>`,
  )
  .join('')

const smooth = (t) => (1 - Math.cos(Math.PI * Math.min(1, Math.max(0, t)))) * 0.5
function windowed(t, start, up, end, finish) {
  return smooth((t - start) / (up - start)) * (1 - smooth((t - end) / (finish - end)))
}

function pose(kind, t) {
  const wave = kind === 'wave' ? windowed(t, 0, 0.21, 0.78, 1) : 0
  const leap = kind === 'hop'
  const jump = leap ? Math.max(0, 1 - ((t - 0.43) / 0.28) ** 2) : 0
  const squash = leap
    ? windowed(t, 0, 0.08, 0.08, 0.2) + windowed(t, 0.63, 0.74, 0.74, 0.92) * 0.8
    : 0
  const idle = kind === 'idle' ? Math.sin(Math.PI * t) ** 2 : 0
  const blink = leap
    ? windowed(t, 0.12, 0.22, 0.61, 0.73)
    : kind === 'idle'
      ? windowed(t, 0.31, 0.4, 0.47, 0.57)
      : 0
  const swing = wave * Math.sin((t - 0.14) * Math.PI * 7)
  return {
    wave: wave + jump * 0.7,
    swing,
    blink,
    jump,
    squash,
    bob: -1.8 * idle - wave * 1.4 + 0.75 * swing + 3 * squash - jump * 1.2,
    tilt: -5.2 * wave + 1.5 * idle + 3 * jump,
    flick: kind === 'idle' ? windowed(t, 0.1, 0.24, 0.25, 0.39) * -10 : 7 * swing - 10 * jump,
    glance: wave * 0.8,
    smile: wave * 0.88 + jump,
    sway: -10 * idle - 8 * wave + 3 * swing - 9 * jump,
    glint: leap ? windowed(t, 0.2, 0.37, 0.57, 0.95) : wave,
  }
}

function sparkle(x, y, r, rot) {
  return `<g transform="translate(${x} ${y}) rotate(${rot}) scale(${r})">
    <path d="M0 -1 Q.14 -.16 .85 0 Q.14 .16 0 1 Q-.14 .16 -.85 0 Q-.14 -.16 0 -1" fill="#ffcb44" stroke="#e98827" stroke-width=".16"/>
    <path d="M0 -.62 L.09 0 H-.39Z" fill="white"/>
  </g>`
}

module.exports = (kind, t, side = 256, background = 'none') => {
  const m = pose(kind, t)
  const bounce = -10 * m.jump
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${side}" height="${side}" viewBox="0 0 128 128" stroke-linecap="round" stroke-linejoin="round">
  <defs>${gradients}
    <radialGradient id="shade"><stop stop-color="#502635" stop-opacity=".26"/><stop offset="1" stop-color="#502635" stop-opacity="0"/></radialGradient>
  </defs>
  <rect width="128" height="128" fill="${background}"/>
  <g transform="translate(64 67) scale(.925) translate(-64 -67)">
  <ellipse cx="60" cy="115" rx="${43 - 10 * m.jump}" ry="6" fill="url(#shade)"/>
  <g transform="translate(0 ${bounce})">
    ${body(m)}
    ${face(m)}
    ${paw(1, m)}
  </g>
  ${m.glint > 0 ? sparkle(109 + 3 * m.glint, 40 - 6 * m.glint, 7 * m.glint, 10) + sparkle(116, 50 - m.glint * 3, 3.6 * m.glint, 8) : ''}
  ${m.jump > 0 ? sparkle(16, 45, 6 * m.jump, -9) + sparkle(18, 25, 4 * m.jump, -9) : ''}
  </g></svg>`
}

module.exports.parts = { gradients, windowed, sparkle }
