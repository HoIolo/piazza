// Lili resting on the upper lip of the composer. Contact line y=82, overhang 14.
const face = require('./face.cjs')
const { gradients, sparkle, windowed } = require('./panda.cjs').parts

function pose(action, t) {
  const pulse = (name, ...range) => (action === name ? windowed(t, ...range) : 0)
  const idle = pulse('idle', 0, 0.45, 0.46, 1)
  const type = pulse('type', 0, 0.33, 0.62, 1)
  const watch = pulse('watch', 0, 0.35, 0.66, 1)
  const love = pulse('love', 0, 0.2, 0.75, 1)
  const sleep = pulse('sleep', 0, 0.42, 0.6, 1)
  const joy = pulse('joy', 0, 0.24, 0.68, 1)
  const bounce = Math.sin(t * Math.PI * 5)
  const wag = bounce * (love + joy + 0.45 * watch)
  return {
    type,
    watch,
    love,
    sleep,
    joy,
    bob: 3.5 * sleep + type * 2 - 2.4 * idle - 4 * watch + love * (2 - bounce) - joy * (4 + bounce),
    tilt: -5 * watch + 3 * type + 7 * bounce * love + 3 * sleep - 2 * joy,
    blink: sleep + love + pulse('idle', 0.29, 0.4, 0.48, 0.6) + pulse('joy', 0.14, 0.24, 0.49, 0.6),
    smile: love + joy + watch * 0.24,
    glance: -2.2 * watch - type * 1.4,
    lookY: 2.4 * type - 2.8 * watch,
    flick: -13 * pulse('idle', 0.54, 0.69, 0.7, 0.9) + 7 * wag + sleep * 10 + type * 4,
    sway: 12 * idle - 9 * watch - 6 * type + 11 * wag + 14 * sleep,
    knead: (type + love * 0.6) * Math.sin(t * Math.PI * 4),
  }
}

function tail(angle) {
  const contour = 'M124 66 C155 70 140 26 164 19 Q175 16 180 25 C196 53 169 85 134 79Z'
  return `<g transform="translate(-3 0) rotate(${angle} 137 68)">
    <clipPath id="tail"><path d="${contour}"/></clipPath>
    <path d="${contour}" fill="url(#fur)"/>
    <g clip-path="url(#tail)">
      <path d="M142 36 Q166 29 187 50 L182 61 Q169 42 142 46 Z M135 57 Q154 48 172 74 L159 81 Q154 64 135 65" fill="#ad4132"/>
      <path d="M142 33 Q154 29 160 32 L159 27 L167 32 Q178 33 187 42 L187 10 H141Z" fill="url(#cream)"/>
      <path d="M175 19 Q191 60 140 75 L129 86 H191 V20" fill="#722336" opacity=".16"/>
      <path d="M154 34 Q158 24 165 23" stroke="white" stroke-width="3.4" fill="none"/>
    </g>
    <path d="${contour}" stroke="#582d2b" stroke-width="2.3" fill="none"/>
  </g>`
}

const body = `
  <path d="M62 80 L72 45 C108 30 143 39 151 64 Q157 81 141 81Z" fill="url(#coat)" stroke="#582d2b" stroke-width="2.3"/>
  <path d="M82 53 Q103 30 134 47 C142 52 136 58 126 59 Q102 62 82 53" fill="url(#belly)"/>
  <path d="M103 42 Q115 39 124 44" fill="none" stroke="#ffd38b" stroke-width="2.2"/>
  <path d="M115 80 Q126 69 133 68 C142 65 150 70 149 77 Q149 82 142 82Z" fill="url(#choco)" stroke="#582d2b" stroke-width="2.1"/>
  <path d="M86 44 Q110 45 122 57 L115 59 L118 65 Q108 64 98 57 Q99 77 82 82 L64 77Z" fill="url(#scarf)" stroke="#592d2d" stroke-width="2"/>
  <path d="M101 54 L104 61 L111 63 L104 67 L102 73 L98 67 L91 65 L98 61Z" fill="#ffd25f" stroke="#743632" stroke-width="1.8"/>`

function paw(x, y, angle) {
  return `<g transform="translate(${x} ${y}) rotate(${angle})">
    <path d="M-10 0 C-9 -14 8 -13 10 -1 C13 14 -11 15 -10 0" fill="url(#choco)" stroke="#4c292c" stroke-width="2.3"/>
    <path d="M-6 -3 Q-3 -8 2 -6" fill="none" stroke="#a85842" stroke-width="2" />
    <path d="M-4 6 L-3 3 M2 6 L2 3" stroke="#c18261" stroke-width="1.7"/>
  </g>`
}

function heart(x, y, r) {
  return `<g transform="translate(${x} ${y}) rotate(10) scale(${r})">
    <path d="M0 -4 C6 -13 17 -3 0 9 C-17 -3 -6 -13 0 -4" fill="#ff7181" stroke="#cd3b57" stroke-width="1.4"/>
    <path d="M-5 -2 Q-4 -5 -2 -4" stroke="#fff1e5" stroke-width="1.6" fill="none"/>
  </g>`
}

function accents(m, t) {
  if (m.love)
    return heart(114 + t * 8, 38 - t * 29, 1.1 * m.love) + heart(132, 45 - t * 23, m.love * 0.57)
  if (m.joy) return sparkle(116, 31 - m.joy * 9, 10 * m.joy, 8) + sparkle(132, 31, 5 * m.joy, 16)
  if (m.sleep)
    return `<path transform="translate(107 ${35 - m.sleep * 4}) scale(${m.sleep}) rotate(-10)"
    d="M0 0h6l-6 6h6 M13 -12h10L13 -2h10" stroke="#8495b2" stroke-width="2.8" fill="none"/>`
  return ''
}

module.exports = (action, t, height = 96) => {
  const m = pose(action, t)
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${height * 2}" height="${height}" viewBox="0 0 192 96" stroke-linecap="round" stroke-linejoin="round">
    <defs>${gradients}
      <radialGradient id="shadow"><stop stop-color="#422131" stop-opacity=".3"/><stop offset="1" stop-color="#422131" stop-opacity="0"/></radialGradient>
    </defs>
    <ellipse cx="88" cy="82" rx="82" ry="6" fill="url(#shadow)"/>
    ${tail(m.sway)}
    ${body}
    <g transform="translate(-7 5) scale(1 .928)">${face(m)}</g>
    ${paw(33, 81 - 4 * Math.max(0, m.knead), 13)}
    ${paw(81, 81 - 4 * Math.max(0, -m.knead), -14)}
    ${accents(m, t)}
  </svg>`
}
