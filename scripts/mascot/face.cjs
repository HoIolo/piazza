// A pair of ears pivot independently behind the cheek silhouette.
const ear = (side, tilt) => `
<g transform="translate(64 0) scale(${side} 1) rotate(${tilt} 25 35)">
  <path d="M10 27 Q21 11 34 12 C39 12 42 28 35 44Z" fill="#fff1d9" stroke="#572f2b" stroke-width="2.15"/>
  <path d="M15 27 Q24 16 33 16 Q38 19 34 37Z" fill="url(#inner)"/>
  <path d="M19 27 Q26 19 32 20 Q35 24 32 31L30 28L30 32Z" fill="#ff9d83"/>
  <path d="M21 20 Q27 15 33 14.5" stroke="#fff" stroke-width="1.8" fill="none"/>
</g>`

const outline =
  'M26 47 C28 30 40 21 56 20 Q54 17 51 16 Q58 15 63 18 Q65 15 72 15 L69 20 C88 21 100 33 102 47 L105 51 L102 52 Q107 64 93 73 Q82 81 64 81 Q44 81 34 73 Q21 64 26 52 L23 51 Z'
const cream =
  'M26 51 Q33 55 38 48 Q40 45 41 40 Q48 43 51 55 Q55 60 64 60 Q76 60 79 50 Q82 42 87 40 Q88 54 102 51 L107 48 L108 85 H18 L20 47Z'

function eye(side, { blink, smile, glance, lookY = 0, sleep = 0 }) {
  const h = 1 - blink
  const shine = side * -1.35
  return `
  <g transform="translate(64 0) scale(${side} 1) translate(-64 0)">
    <path d="M74 55 Q76 48 80 46 Q90 53 94 54 L90 58 L96 58 Q92 64 82 65 Q74 63 74 55" fill="#b64b35" opacity=".84"/>
    <path d="M73 41 C74 36 83 35 84 38 Q85 40 80 41 Q76 41 74 43Z" fill="#fff5d9"/>
    <ellipse cx="92" cy="63" rx="5.6" ry="2.6" fill="#ff9a83" opacity=".88"/>
    <path d="M90 62L89 64M94 62L93 64" stroke="#ff7463" stroke-width="1.05"/>
    <g transform="translate(${78 + glance * side} ${54 + lookY}) scale(1 ${Math.max(0.04, h)})" opacity="${Math.min(1, h * 3)}">
      <ellipse cy="-0.6" rx="5.15" ry="6.3" fill="#572023" opacity=".55"/>
      <ellipse rx="4.9" ry="5.8" fill="url(#eye)"/>
      <ellipse cx="${shine}" cy="-2.5" rx="1.68" ry="1.6" fill="white"/>
      <ellipse cx="${-shine}" cy="2.7" rx=".88" ry=".78" fill="#ffc78d"/>
    </g>
    <path d="M73 55 Q78 ${50 - 3 * smile + 10 * sleep} 83 55" stroke="#402125" stroke-width="2.6" fill="none" opacity="${blink}"/>
  </g>`
}

function face(m) {
  return `
  <g transform="translate(0 ${m.bob}) rotate(${m.tilt} 64 71)">
    ${ear(-1, m.flick)}
    ${ear(1, -m.flick * 0.6)}
    <path d="${outline}" fill="url(#fur)"/>
    <clipPath id="face"><path d="${outline}"/></clipPath>
    <g clip-path="url(#face)">
      <path d="M29 42 Q33 23 57 20 L72 18 Q90 21 98 37 Q88 27 73 26 Q71 32 65 34 L65 29 L59 34 L59 27 Q41 27 29 42" fill="#ffbe68" opacity=".78"/>
      <path d="M36 35 Q43 27 51 26" stroke="#ffda92" fill="none" stroke-width="2.6"/>
      <path d="${cream}" fill="url(#cream)"/>
      <path d="M22 56 Q29 75 64 75 Q98 75 106 56 L106 86 H21Z" fill="#e98557" opacity=".21"/>
      ${eye(-1, m)}
      ${eye(1, m)}
      <path d="M49 63 Q51 55 58 56 Q64 53 70 56 Q77 55 79 63 C82 75 46 75 49 63" fill="#fff9e9"/>
      <path d="M60 58 Q64 56.3 68 58 C70 59 66 62.4 64 62.4 S58 59 60 58" fill="#44232a"/>
      <path d="M62 58.8 L64 58.6" stroke="#b47260" stroke-width="1.1"/>
      <g transform="translate(64 65) scale(${1 + m.smile * 0.12} ${0.35 + m.smile * 0.82})">
        <path d="M-4 0 Q-3 8 0 8 Q3 8 4 0Z" fill="#61212a"/>
        <path d="M-2.5 4 Q0 2 2.5 4 Q0 10 -2.5 4" fill="#ff877c"/>
      </g>
      <path d="M58 64 Q61 67.5 64 64 Q67 67.5 70 64" stroke="#56272a" stroke-width="1.8" fill="none"/>
    </g>
    <path d="${outline}" fill="none" stroke="#582d2b" stroke-width="2.15"/>
  </g>`
}

module.exports = face
